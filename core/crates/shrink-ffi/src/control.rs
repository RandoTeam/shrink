//! Управление заданиями через FFI: манифест, пауза/возобновление, температурная
//! пауза, ступени мощности, умный поток фото и события прогресса.
//!
//! Важно: это управляющий контур (состояния, флаги, события). Исполнение
//! медиа-конвертации в этом контуре подключается отдельными шагами (39–42);
//! до этого `start_job` создаёт манифест и переводит задание в `running`,
//! не помечая файлы успешными и не запуская FFmpeg. Однофайловые
//! `convert_photo`/`convert_video` доступны в [`crate::convert`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use shrink_core::MediaItem;
use shrink_core::model::{MediaKind, PhotoSettings, VideoSettings};
use shrink_core::validation::{validate_photo_settings, validate_video_settings};
use shrink_image::ImageError;
use shrink_pipeline::{
    ItemState, JobErrorInfo, JobItem, JobManifest, JobPhase, JobState, PhotoFlowDecision,
    PhotoFlowInput, PowerMode, RunPolicy, SocInfo, SocProfile, ThermalDecision, ThermalPolicy,
    compute_photo_flow, detect_profile, sanitize_relative_path, threads_table,
};
use shrink_video::{FfmpegProgress, VideoError, VideoRunOptions};

use crate::api::{FfiError, parse_json, to_json};
use crate::events::{JobEvent, ProgressListener, overall_percent};

#[derive(Debug, Deserialize)]
struct StartJobItem {
    media: MediaItem,
    relative_output_path: String,
    /// Локальный вход для реального раннера (если не задан — используется `media.uri`,
    /// когда это путь файловой системы; content:// требует предварительной выгрузки).
    #[serde(default)]
    input_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StartJobRequest {
    #[serde(default)]
    job_id: Option<String>,
    #[serde(default)]
    created_at_ms: i64,
    #[serde(default)]
    output_root: String,
    items: Vec<StartJobItem>,
    #[serde(default)]
    run_policy: RunPolicy,
    #[serde(default)]
    thermal_policy: Option<ThermalPolicy>,
    #[serde(default)]
    photo_flow_input: Option<PhotoFlowInput>,
    /// Путь к ffmpeg/бинарнику для реального раннера; без него `start_job` остаётся
    /// управляющим контуром (совместимость с шагами 25/существующими тестами).
    #[serde(default)]
    ffmpeg_path: Option<String>,
    #[serde(default)]
    photo_settings: Option<PhotoSettings>,
    #[serde(default)]
    video_settings: Option<VideoSettings>,
    #[serde(default)]
    soc_info: Option<SocInfo>,
}

#[derive(Debug)]
struct RunnerRuntime {
    cancel: Arc<AtomicBool>,
    active_items: BTreeSet<String>,
    active_pids: BTreeMap<String, i32>,
    active_staging: BTreeMap<String, PathBuf>,
    active_progress: BTreeMap<String, f32>,
    active_bytes: BTreeMap<String, u64>,
    active_fps: BTreeMap<String, f32>,
}

impl RunnerRuntime {
    fn new() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            active_items: BTreeSet::new(),
            active_pids: BTreeMap::new(),
            active_staging: BTreeMap::new(),
            active_progress: BTreeMap::new(),
            active_bytes: BTreeMap::new(),
            active_fps: BTreeMap::new(),
        }
    }
}

#[derive(Debug)]
struct JobRecord {
    manifest: JobManifest,
    run_policy: RunPolicy,
    flow_input: Option<PhotoFlowInput>,
    flow_decision: Option<PhotoFlowDecision>,
    runner: Option<RunnerRuntime>,
}

#[derive(Default)]
struct ControlState {
    jobs: BTreeMap<String, JobRecord>,
    listener: Option<Arc<dyn ProgressListener>>,
    thermal_policy: ThermalPolicy,
    thermal_paused: bool,
    last_temp_tenths: Option<i32>,
    next_job_seq: u64,
}

/// Снимок глобальной температурной политики (чтобы не держать borrow на `ControlState`).
#[derive(Debug, Clone)]
struct ThermalSnapshot {
    policy: ThermalPolicy,
    paused: bool,
    temp_tenths: Option<i32>,
}

#[derive(Debug, Serialize)]
struct JobControlResponse {
    job_id: String,
    changed: bool,
    manifest: JobManifest,
    flow_decision: Option<PhotoFlowDecision>,
}

#[derive(Debug, Serialize)]
struct BatchResponse {
    changed_job_ids: Vec<String>,
    jobs: Vec<JobControlResponse>,
}

static CONTROL: OnceLock<Mutex<ControlState>> = OnceLock::new();

fn control_lock() -> MutexGuard<'static, ControlState> {
    CONTROL
        .get_or_init(|| Mutex::new(ControlState::default()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn snapshot(state: &ControlState) -> ThermalSnapshot {
    ThermalSnapshot {
        policy: state.thermal_policy.clone(),
        paused: state.thermal_paused,
        temp_tenths: state.last_temp_tenths,
    }
}

fn is_terminal(state: JobState) -> bool {
    matches!(
        state,
        JobState::Completed | JobState::PartiallyCompleted | JobState::Cancelled | JobState::Failed
    )
}

fn refresh_flow(job: &mut JobRecord, snap: &ThermalSnapshot) {
    let Some(input) = job.flow_input.as_mut() else {
        return;
    };
    input.power_mode = job.run_policy.power_mode;
    input.thermal_policy.clone_from(&snap.policy);
    input.current_temp_tenths = snap.temp_tenths;
    input.thermal_paused = snap.paused || job.manifest.user_paused;
    if is_terminal(job.manifest.state) {
        job.flow_decision = None;
    } else {
        job.flow_decision = Some(compute_photo_flow(input));
    }
}

fn build_event(
    job: &JobRecord,
    snap: &ThermalSnapshot,
    message: Option<&str>,
    resumed: bool,
) -> JobEvent {
    let counts = job.manifest.counts();
    let terminal = is_terminal(job.manifest.state);
    let paused_dispatch = snap.paused || job.manifest.user_paused || job.manifest.thermal_hold;
    let mut event = JobEvent::new(job.manifest.job_id.clone());
    event.state = match job.manifest.state {
        JobState::Paused => Some(ItemState::Paused),
        JobState::Cancelled => Some(ItemState::Cancelled),
        _ => None,
    };
    let (active_sum, active_workers) = job.runner.as_ref().map_or((0.0, 0), |runner| {
        let sum: f32 = runner.active_progress.values().sum();
        (
            sum.clamp(0.0, (counts.pending + counts.paused) as f32),
            u32::try_from(runner.active_items.len()).unwrap_or(u32::MAX),
        )
    });
    event.job_state = Some(job.manifest.state);
    event.overall_percent = overall_percent(&counts, active_sum, terminal);
    event.active_workers = active_workers;
    event.pause_reason = job.manifest.pause_reason;
    event.power_mode = Some(job.run_policy.power_mode);
    event.thermal_temp_c = snap.temp_tenths.map(|tenths| tenths as f32 / 10.0);
    event.parallel_workers = if terminal || paused_dispatch {
        0
    } else {
        job.flow_decision
            .as_ref()
            .map_or(0, |decision| decision.workers)
    };
    event.flow_decision = if terminal {
        None
    } else {
        job.flow_decision.clone()
    };
    event.resumed = resumed;
    event.message = message.map(str::to_owned);
    event.counts = Some(counts);
    event
}

#[allow(clippy::too_many_arguments)]
fn build_item_event(
    job: &JobRecord,
    snap: &ThermalSnapshot,
    item_id: &str,
    state: ItemState,
    phase: Option<JobPhase>,
    progress: f32,
    bytes_written: u64,
    fps: Option<f32>,
    message: Option<&str>,
) -> JobEvent {
    let mut event = build_event(job, snap, message, false);
    event.item_id = Some(item_id.to_owned());
    event.state = Some(state);
    event.phase = phase;
    event.progress = progress;
    event.bytes_written = bytes_written;
    event.fps = fps;
    event
}

fn emit_events(listener: Option<Arc<dyn ProgressListener>>, events: &[JobEvent]) {
    let Some(listener) = listener else {
        return;
    };
    for event in events {
        if let Ok(json) = serde_json::to_string(&event.clone().normalized()) {
            listener.on_event(json);
        }
    }
}

fn response_for(job_id: &str, changed: bool, job: &JobRecord) -> JobControlResponse {
    JobControlResponse {
        job_id: job_id.to_owned(),
        changed,
        manifest: job.manifest.clone(),
        flow_decision: job.flow_decision.clone(),
    }
}

fn job_not_found(operation: &str, job_id: &str) -> FfiError {
    FfiError::invalid(format!("{operation}: задание не найдено: {job_id}"))
}

fn parse_flow_input(input: &PhotoFlowInput, label: &str) -> Result<(), FfiError> {
    if input.logical_cores == 0 {
        return Err(FfiError::invalid(format!(
            "{label}: photo_flow_input.logical_cores должен быть >= 1"
        )));
    }
    input
        .thermal_policy
        .validate()
        .map_err(|error| FfiError::invalid(format!("{label}: {error}")))?;
    Ok(())
}

#[derive(Debug, Clone)]
struct RunnerConfig {
    job_id: String,
    ffmpeg: PathBuf,
    photo_settings: PhotoSettings,
    video_settings: VideoSettings,
    soc_profile: SocProfile,
    logical_cores: u32,
    inputs: Vec<PathBuf>,
    outputs: Vec<PathBuf>,
}

enum WorkerAction {
    Photo {
        index: usize,
        item_id: String,
        input: PathBuf,
        output: PathBuf,
        staging: PathBuf,
        settings: PhotoSettings,
        threads: u32,
    },
    Video {
        index: usize,
        item_id: String,
        input: PathBuf,
        output: PathBuf,
        staging: PathBuf,
        settings: VideoSettings,
        options: VideoRunOptions,
        duration_us: u64,
    },
}

#[derive(Debug)]
enum WorkerResult {
    Success { output: PathBuf, bytes: u64 },
    Failed { code: String, message: String },
    Cancelled,
}

fn staging_path_for(output: &Path) -> PathBuf {
    let name = output
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("output");
    let staging_name = format!(".shrink-part-{name}");
    output.parent().map_or_else(
        || PathBuf::from(&staging_name),
        |parent| parent.join(&staging_name),
    )
}

fn cleanup_staging(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn sync_job_processes(job: &JobRecord) {
    let Some(runtime) = job.runner.as_ref() else {
        return;
    };
    let cancel = runtime.cancel.load(Ordering::Relaxed)
        || job.manifest.state == JobState::Cancelled
        || is_terminal(job.manifest.state);
    let paused = job.manifest.user_paused || job.manifest.thermal_hold;
    for pid in runtime.active_pids.values() {
        let _ = if cancel {
            shrink_exec::terminate_pid(*pid)
        } else if paused {
            shrink_exec::pause_pid(*pid)
        } else {
            shrink_exec::resume_pid(*pid)
        };
    }
}

fn emit_events_for(listener: Option<Arc<dyn ProgressListener>>, events: &[JobEvent]) {
    emit_events(listener, events);
}

fn worker_emit(
    cfg: &RunnerConfig,
    event_item: (
        &str,
        ItemState,
        Option<JobPhase>,
        f32,
        u64,
        Option<f32>,
        Option<&str>,
    ),
) {
    let (item_id, state, phase, progress, bytes, fps, message) = event_item;
    let (listener, events) = {
        let mut guard = control_lock();
        let snap = snapshot(&guard);
        let listener = guard.listener.clone();
        let mut events = Vec::new();
        if let Some(job) = guard.jobs.get_mut(&cfg.job_id) {
            if let Some(runtime) = job.runner.as_mut() {
                runtime
                    .active_progress
                    .insert(item_id.to_owned(), progress.clamp(0.0, 1.0));
                runtime.active_bytes.insert(item_id.to_owned(), bytes);
                if let Some(fps) = fps {
                    runtime.active_fps.insert(item_id.to_owned(), fps);
                }
            }
            events.push(build_item_event(
                job, &snap, item_id, state, phase, progress, bytes, fps, message,
            ));
        }
        (listener, events)
    };
    emit_events_for(listener, &events);
}

fn worker_register_process(cfg: &RunnerConfig, item_id: &str, pid: i32) -> (bool, bool) {
    let guard_job = {
        let mut guard = control_lock();
        let Some(job) = guard.jobs.get_mut(&cfg.job_id) else {
            return (true, true);
        };
        let cancel = job
            .runner
            .as_ref()
            .is_some_and(|runtime| runtime.cancel.load(Ordering::Relaxed))
            || job.manifest.state == JobState::Cancelled;
        let paused = job.manifest.user_paused || job.manifest.thermal_hold;
        if let Some(runtime) = job.runner.as_mut() {
            runtime.active_pids.insert(item_id.to_owned(), pid);
        }
        (cancel, paused)
    };
    (guard_job.0, guard_job.1)
}

fn wait_while_paused_or_cancelled(cfg: &RunnerConfig) -> bool {
    loop {
        let (cancelled, paused) = {
            let guard = control_lock();
            match guard.jobs.get(&cfg.job_id) {
                Some(job) => {
                    let cancel = job
                        .runner
                        .as_ref()
                        .is_some_and(|runtime| runtime.cancel.load(Ordering::Relaxed))
                        || job.manifest.state == JobState::Cancelled;
                    let paused = job.manifest.user_paused || job.manifest.thermal_hold;
                    (cancel, paused)
                }
                None => (true, false),
            }
        };
        if cancelled {
            return true;
        }
        if !paused {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn finish_worker_item(
    cfg: &RunnerConfig,
    index: usize,
    item_id: &str,
    result: WorkerResult,
    progress_fallback: f32,
) {
    let (listener, events) = {
        let mut guard = control_lock();
        let snap = snapshot(&guard);
        let listener = guard.listener.clone();
        let mut events = Vec::new();
        if let Some(job) = guard.jobs.get_mut(&cfg.job_id) {
            let last_progress = job
                .runner
                .as_ref()
                .and_then(|runtime| runtime.active_progress.get(item_id).copied())
                .unwrap_or(progress_fallback);
            let last_bytes = job
                .runner
                .as_ref()
                .and_then(|runtime| runtime.active_bytes.get(item_id).copied())
                .unwrap_or(0);
            let cancelled_job = job
                .runner
                .as_ref()
                .is_some_and(|runtime| runtime.cancel.load(Ordering::Relaxed))
                || job.manifest.state == JobState::Cancelled;
            if let Some(runtime) = job.runner.as_mut() {
                if let Some(path) = runtime.active_staging.remove(item_id) {
                    cleanup_staging(&path);
                }
                runtime.active_pids.remove(item_id);
                runtime.active_items.remove(item_id);
                runtime.active_progress.remove(item_id);
                runtime.active_bytes.remove(item_id);
                runtime.active_fps.remove(item_id);
            }
            let effective = if cancelled_job {
                WorkerResult::Cancelled
            } else {
                result
            };
            match effective {
                WorkerResult::Success { output, bytes } => {
                    job.manifest.complete_item(
                        index,
                        bytes,
                        Some(output.to_string_lossy().into_owned()),
                        Vec::new(),
                    );
                    events.push(build_item_event(
                        job,
                        &snap,
                        item_id,
                        ItemState::Succeeded,
                        Some(JobPhase::Done),
                        1.0,
                        bytes,
                        None,
                        None,
                    ));
                }
                WorkerResult::Failed { code, message } => {
                    job.manifest
                        .fail_item(index, JobErrorInfo::new(code, message.clone()));
                    events.push(build_item_event(
                        job,
                        &snap,
                        item_id,
                        ItemState::Failed,
                        Some(JobPhase::Done),
                        last_progress.clamp(0.0, 1.0),
                        last_bytes,
                        None,
                        Some(&message),
                    ));
                }
                WorkerResult::Cancelled => {
                    job.manifest.cancel_item(index, "Отменено пользователем");
                    events.push(build_item_event(
                        job,
                        &snap,
                        item_id,
                        ItemState::Cancelled,
                        Some(JobPhase::Done),
                        last_progress.clamp(0.0, 1.0),
                        last_bytes,
                        None,
                        Some("Отменено"),
                    ));
                }
            }
            refresh_flow(job, &snap);
        }
        (listener, events)
    };
    emit_events_for(listener, &events);
}

fn image_error_code(error: &ImageError) -> &'static str {
    match error {
        ImageError::Validation(_) | ImageError::FeatureBlocked(_) => "invalid_settings",
        ImageError::Unsupported(_) => "unsupported",
        ImageError::FeatureVerification(_) => "verification",
        _ => "engine",
    }
}

fn video_error_code(error: &VideoError) -> &'static str {
    match error {
        VideoError::Validation(_) | VideoError::FeatureBlocked(_) => "invalid_settings",
        VideoError::Unsupported(_) => "unsupported",
        VideoError::Verification(_) => "verification",
        _ => "engine",
    }
}

#[allow(clippy::too_many_arguments)]
fn run_photo_worker(
    cfg: RunnerConfig,
    index: usize,
    item_id: String,
    input: PathBuf,
    output: PathBuf,
    staging: PathBuf,
    settings: PhotoSettings,
    threads: u32,
) {
    let cancelled_before = {
        let guard = control_lock();
        guard.jobs.get(&cfg.job_id).is_none_or(|job| {
            job.runner
                .as_ref()
                .is_some_and(|runtime| runtime.cancel.load(Ordering::Relaxed))
                || job.manifest.state == JobState::Cancelled
        })
    };
    if cancelled_before {
        cleanup_staging(&staging);
        finish_worker_item(&cfg, index, &item_id, WorkerResult::Cancelled, 0.0);
        return;
    }
    let result = (|| -> WorkerResult {
        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
            && !parent.exists()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            return WorkerResult::Failed {
                code: "io".to_owned(),
                message: format!("не удалось создать папку {}: {error}", parent.display()),
            };
        }
        if output.exists() {
            return WorkerResult::Failed {
                code: "io".to_owned(),
                message: format!("файл уже существует (без перезаписи): {}", output.display()),
            };
        }
        match shrink_image::convert_photo(&cfg.ffmpeg, &input, &staging, &settings, threads.max(1))
        {
            Ok(converted) => {
                if wait_while_paused_or_cancelled(&cfg) {
                    return WorkerResult::Cancelled;
                }
                match std::fs::rename(&staging, &output) {
                    Ok(()) => WorkerResult::Success {
                        output,
                        bytes: converted.bytes,
                    },
                    Err(error) => WorkerResult::Failed {
                        code: "io".to_owned(),
                        message: format!("публикация {} не удалась: {error}", output.display()),
                    },
                }
            }
            Err(error) => {
                if wait_while_paused_or_cancelled(&cfg) {
                    return WorkerResult::Cancelled;
                }
                WorkerResult::Failed {
                    code: image_error_code(&error).to_owned(),
                    message: error.to_string(),
                }
            }
        }
    })();
    cleanup_staging(&staging);
    finish_worker_item(&cfg, index, &item_id, result, 0.0);
}

#[allow(clippy::too_many_arguments)]
fn run_video_worker(
    cfg: RunnerConfig,
    index: usize,
    item_id: String,
    input: PathBuf,
    output: PathBuf,
    staging: PathBuf,
    settings: VideoSettings,
    options: VideoRunOptions,
    duration_us: u64,
) {
    let cancel_flag = {
        let guard = control_lock();
        guard.jobs.get(&cfg.job_id).and_then(|job| {
            job.runner
                .as_ref()
                .map(|runtime| Arc::clone(&runtime.cancel))
        })
    };
    if cancel_flag
        .as_ref()
        .is_some_and(|flag| flag.load(Ordering::Relaxed))
    {
        cleanup_staging(&staging);
        finish_worker_item(&cfg, index, &item_id, WorkerResult::Cancelled, 0.0);
        return;
    }
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        finish_worker_item(
            &cfg,
            index,
            &item_id,
            WorkerResult::Failed {
                code: "io".to_owned(),
                message: format!("не удалось создать папку {}: {error}", parent.display()),
            },
            0.0,
        );
        return;
    }
    if output.exists() {
        finish_worker_item(
            &cfg,
            index,
            &item_id,
            WorkerResult::Failed {
                code: "io".to_owned(),
                message: format!("файл уже существует (без перезаписи): {}", output.display()),
            },
            0.0,
        );
        return;
    }
    let mut process =
        match shrink_video::spawn_video(&cfg.ffmpeg, &input, &staging, &settings, &options) {
            Ok(process) => process,
            Err(error) => {
                cleanup_staging(&staging);
                finish_worker_item(
                    &cfg,
                    index,
                    &item_id,
                    WorkerResult::Failed {
                        code: video_error_code(&error).to_owned(),
                        message: error.to_string(),
                    },
                    0.0,
                );
                return;
            }
        };
    let pid = process.pid();
    let (cancel_now, paused_now) = worker_register_process(&cfg, &item_id, pid);
    if cancel_now {
        let _ = shrink_exec::terminate_pid(pid);
        let _ = process.cancel();
        cleanup_staging(&staging);
        finish_worker_item(&cfg, index, &item_id, WorkerResult::Cancelled, 0.0);
        return;
    }
    if paused_now {
        let _ = shrink_exec::pause_pid(pid);
    }
    let mut progress = FfmpegProgress::default();
    let mut last_emit = Instant::now().checked_sub(Duration::from_millis(300));
    loop {
        if cancel_flag
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
        {
            let _ = process.cancel();
            break;
        }
        match process.stdout().recv_timeout(Duration::from_millis(80)) {
            Ok(line) => {
                if progress.apply_line(&line) {
                    let fraction = progress.fraction(duration_us);
                    let bytes = std::fs::metadata(&staging).map_or(0, |meta| meta.len());
                    let now = Instant::now();
                    if last_emit
                        .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(200))
                        || progress.finished
                    {
                        worker_emit(
                            &cfg,
                            (
                                item_id.as_str(),
                                ItemState::Converting,
                                Some(JobPhase::Converting),
                                fraction,
                                bytes,
                                progress.fps,
                                None,
                            ),
                        );
                        last_emit = Some(now);
                    }
                    if progress.finished {
                        break;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let cancelled_after = cancel_flag
        .as_ref()
        .is_some_and(|flag| flag.load(Ordering::Relaxed));
    if cancelled_after {
        let _ = process.cancel();
        cleanup_staging(&staging);
        finish_worker_item(
            &cfg,
            index,
            &item_id,
            WorkerResult::Cancelled,
            progress.fraction(duration_us),
        );
        return;
    }
    let result = (|| -> WorkerResult {
        let finished = match shrink_video::finish_video(
            &mut process,
            &staging,
            settings.container,
            settings.encoder,
        ) {
            Ok(result) => result,
            Err(error) => {
                return WorkerResult::Failed {
                    code: video_error_code(&error).to_owned(),
                    message: error.to_string(),
                };
            }
        };
        if let Err(error) =
            shrink_video::verify::verify_video_output(&cfg.ffmpeg, &input, &staging, &settings)
        {
            return WorkerResult::Failed {
                code: video_error_code(&error).to_owned(),
                message: error.to_string(),
            };
        }
        match std::fs::rename(&staging, &output) {
            Ok(()) => WorkerResult::Success {
                output,
                bytes: finished.bytes,
            },
            Err(error) => WorkerResult::Failed {
                code: "io".to_owned(),
                message: format!("публикация {} не удалась: {error}", output.display()),
            },
        }
    })();
    cleanup_staging(&staging);
    finish_worker_item(
        &cfg,
        index,
        &item_id,
        result,
        progress.fraction(duration_us),
    );
}

fn spawn_workers(cfg: RunnerConfig, actions: Vec<WorkerAction>) {
    for action in actions {
        let cfg_clone = cfg.clone();
        let job_id = cfg.job_id.clone();
        let worker_name = format!("shrink-worker-{job_id}");
        let spawned = std::thread::Builder::new()
            .name(worker_name)
            .spawn(move || match action {
                WorkerAction::Photo {
                    index,
                    item_id,
                    input,
                    output,
                    staging,
                    settings,
                    threads,
                } => {
                    run_photo_worker(
                        cfg_clone, index, item_id, input, output, staging, settings, threads,
                    );
                }
                WorkerAction::Video {
                    index,
                    item_id,
                    input,
                    output,
                    staging,
                    settings,
                    options,
                    duration_us,
                } => {
                    run_video_worker(
                        cfg_clone,
                        index,
                        item_id,
                        input,
                        output,
                        staging,
                        settings,
                        options,
                        duration_us,
                    );
                }
            });
        if let Err(error) = spawned {
            let (listener, events) = {
                let mut guard = control_lock();
                let snap = snapshot(&guard);
                let listener = guard.listener.clone();
                let mut events = Vec::new();
                if let Some(job) = guard.jobs.get_mut(&job_id) {
                    if let Some(runtime) = job.runner.as_mut() {
                        runtime.active_items.clear();
                        runtime.active_progress.clear();
                        runtime.active_staging.clear();
                    }
                    job.manifest.fail_item(
                        0,
                        JobErrorInfo::new(
                            "engine",
                            format!("не удалось запустить воркер: {error}"),
                        ),
                    );
                    refresh_flow(job, &snap);
                    events.push(build_event(
                        job,
                        &snap,
                        Some("Ошибка запуска воркера"),
                        false,
                    ));
                }
                (listener, events)
            };
            emit_events_for(listener, &events);
        }
    }
}

fn runner_loop(cfg: RunnerConfig) {
    loop {
        let mut actions: Vec<WorkerAction> = Vec::new();
        let mut events: Vec<JobEvent> = Vec::new();
        let mut finished = false;
        let listener;
        {
            let mut guard = control_lock();
            let snap = snapshot(&guard);
            listener = guard.listener.clone();
            let Some(job) = guard.jobs.get_mut(&cfg.job_id) else {
                return;
            };
            refresh_flow(job, &snap);
            let terminal = is_terminal(job.manifest.state);
            let active_empty = job
                .runner
                .as_ref()
                .is_none_or(|runtime| runtime.active_items.is_empty());
            let all_terminal = job
                .manifest
                .items
                .iter()
                .all(|item| item.state.is_terminal());
            if all_terminal && active_empty {
                if !terminal {
                    let state = job.manifest.finalize();
                    refresh_flow(job, &snap);
                    let message = match state {
                        JobState::Completed => "Готово",
                        JobState::PartiallyCompleted => "Завершено с ошибками",
                        JobState::Cancelled => "Отменено",
                        JobState::Failed => "Ошибка задания",
                        _ => "Завершено",
                    };
                    events.push(build_event(job, &snap, Some(message), false));
                }
                finished = true;
            } else if job.manifest.can_dispatch() {
                let cores = cfg.logical_cores.max(1);
                let pending_photos: Vec<usize> = job
                    .manifest
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| {
                        item.state == ItemState::Pending && item.media.kind == MediaKind::Photo
                    })
                    .map(|(index, _)| index)
                    .collect();
                let pending_videos: Vec<usize> = job
                    .manifest
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| {
                        item.state == ItemState::Pending && item.media.kind == MediaKind::Video
                    })
                    .map(|(index, _)| index)
                    .collect();
                let active_items: Vec<String> =
                    job.runner.as_ref().map_or_else(Vec::new, |runtime| {
                        runtime.active_items.iter().cloned().collect()
                    });
                let active_photos = active_items
                    .iter()
                    .filter(|id| {
                        job.manifest.items.iter().any(|item| {
                            &item.media.id == *id && item.media.kind == MediaKind::Photo
                        })
                    })
                    .count();
                let active_workers = active_items.len();
                let flow_workers = job
                    .flow_decision
                    .as_ref()
                    .map_or(1, |decision| decision.workers);
                let threads_per_photo = job.flow_decision.as_ref().map_or_else(
                    || job.run_policy.power_mode.threads_for_cores(cores),
                    |decision| decision.threads_per_worker.max(1),
                );
                if !pending_photos.is_empty() {
                    let limit = if job.run_policy.smart_photo_parallelism {
                        flow_workers
                    } else {
                        job.flow_decision
                            .as_ref()
                            .map_or(1, |decision| decision.workers)
                    };
                    let slots = usize::try_from(limit)
                        .unwrap_or(usize::MAX)
                        .saturating_sub(active_photos);
                    for index in pending_photos.into_iter().take(slots) {
                        let item = &mut job.manifest.items[index];
                        if !item.state.is_terminal() {
                            item.state = ItemState::Converting;
                            item.error = None;
                        }
                        let item_id = item.media.id.clone();
                        let input = cfg.inputs[index].clone();
                        let output = cfg.outputs[index].clone();
                        let staging = staging_path_for(&output);
                        if let Some(runtime) = job.runner.as_mut() {
                            runtime.active_items.insert(item_id.clone());
                            runtime
                                .active_staging
                                .insert(item_id.clone(), staging.clone());
                            runtime.active_progress.insert(item_id.clone(), 0.0);
                            runtime.active_bytes.insert(item_id.clone(), 0);
                        }
                        actions.push(WorkerAction::Photo {
                            index,
                            item_id: item_id.clone(),
                            input,
                            output,
                            staging,
                            settings: cfg.photo_settings.clone(),
                            threads: threads_per_photo,
                        });
                        events.push(build_item_event(
                            job,
                            &snap,
                            &item_id,
                            ItemState::Converting,
                            Some(JobPhase::Converting),
                            0.0,
                            0,
                            None,
                            None,
                        ));
                    }
                } else if !pending_videos.is_empty() && active_workers == 0 {
                    let index = pending_videos[0];
                    let item = &mut job.manifest.items[index];
                    if !item.state.is_terminal() {
                        item.state = ItemState::Converting;
                        item.error = None;
                    }
                    let item_id = item.media.id.clone();
                    let input = cfg.inputs[index].clone();
                    let output = cfg.outputs[index].clone();
                    let staging = staging_path_for(&output);
                    let duration_us = item.media.duration_ms.saturating_mul(1000).max(1);
                    let threads = job.run_policy.power_mode.threads_for_cores(cores);
                    let options = VideoRunOptions {
                        threads: threads.max(1),
                        soc_profile: cfg.soc_profile,
                        input_width: item.media.width,
                        input_height: item.media.height,
                    };
                    if let Some(runtime) = job.runner.as_mut() {
                        runtime.active_items.insert(item_id.clone());
                        runtime
                            .active_staging
                            .insert(item_id.clone(), staging.clone());
                        runtime.active_progress.insert(item_id.clone(), 0.0);
                        runtime.active_bytes.insert(item_id.clone(), 0);
                    }
                    actions.push(WorkerAction::Video {
                        index,
                        item_id: item_id.clone(),
                        input,
                        output,
                        staging,
                        settings: cfg.video_settings.clone(),
                        options,
                        duration_us,
                    });
                    events.push(build_item_event(
                        job,
                        &snap,
                        &item_id,
                        ItemState::Converting,
                        Some(JobPhase::Converting),
                        0.0,
                        0,
                        None,
                        None,
                    ));
                }
                refresh_flow(job, &snap);
            }
        }
        emit_events_for(listener, &events);
        let had_events = !events.is_empty();
        let had_actions = !actions.is_empty();
        if had_actions {
            spawn_workers(cfg.clone(), actions);
        }
        if finished {
            return;
        }
        if !had_events && !had_actions {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

fn spawn_runner(cfg: RunnerConfig) {
    let name = format!("shrink-runner-{}", cfg.job_id);
    let _ = std::thread::Builder::new()
        .name(name)
        .spawn(move || runner_loop(cfg));
}

/// Регистрирует (заменяет) колбэк событий прогресса.
#[uniffi::export]
pub fn set_progress_listener(listener: Arc<dyn ProgressListener>) -> Result<String, FfiError> {
    let mut guard = control_lock();
    guard.listener = Some(listener);
    to_json(&json!({ "registered": true }))
}

/// Убирает колбэк событий прогресса.
#[uniffi::export]
pub fn clear_progress_listener() -> Result<String, FfiError> {
    let mut guard = control_lock();
    let cleared = guard.listener.take().is_some();
    drop(guard);
    to_json(&json!({ "cleared": cleared }))
}

/// Ступень мощности → число потоков для N логических ядер.
#[uniffi::export]
pub fn power_threads(mode: u8, logical_cores: u32) -> Result<u32, FfiError> {
    let parsed = PowerMode::from_u8(mode)
        .ok_or_else(|| FfiError::invalid(format!("power_threads: ступень {mode} вне 1..=5")))?;
    if logical_cores == 0 {
        return Err(FfiError::invalid(
            "power_threads: logical_cores должен быть >= 1",
        ));
    }
    Ok(parsed.threads_for_cores(logical_cores))
}

/// Таблица потоков для всех 5 ступеней мощности (L1..L5) при N ядрах.
#[uniffi::export]
pub fn power_threads_table(logical_cores: u32) -> Result<Vec<u32>, FfiError> {
    if logical_cores == 0 {
        return Err(FfiError::invalid(
            "power_threads_table: logical_cores должен быть >= 1",
        ));
    }
    Ok(threads_table(logical_cores).to_vec())
}

/// Создаёт задание (манифест) и переводит его в `running` (управляющий контур).
///
/// Вход: `{job_id?, created_at_ms?, output_root?, items[{media, relative_output_path}],
/// run_policy?, thermal_policy?, photo_flow_input?}`.
/// Выход: JSON `{job_id, changed, manifest, flow_decision}`.
#[uniffi::export]
pub fn start_job(request_json: String) -> Result<String, FfiError> {
    let request: StartJobRequest = parse_json("start_job", &request_json)?;
    if request.items.is_empty() {
        return Err(FfiError::invalid("start_job: список файлов пуст"));
    }
    request
        .run_policy
        .validate()
        .map_err(|error| FfiError::invalid(format!("start_job: {error}")))?;
    if let Some(policy) = &request.thermal_policy {
        policy
            .validate()
            .map_err(|error| FfiError::invalid(format!("start_job: {error}")))?;
    }
    if let Some(input) = &request.photo_flow_input {
        parse_flow_input(input, "start_job")?;
    }

    let mut items = Vec::with_capacity(request.items.len());
    let input_paths: Vec<Option<String>> = request
        .items
        .iter()
        .map(|item| item.input_path.clone())
        .collect();
    for item in &request.items {
        let relative = sanitize_relative_path(&item.relative_output_path).ok_or_else(|| {
            FfiError::invalid(format!(
                "start_job: недопустимый относительный путь выхода «{}»",
                item.relative_output_path
            ))
        })?;
        items.push(JobItem::new(item.media.clone(), relative));
    }

    let mut guard = control_lock();
    if let Some(policy) = &request.thermal_policy {
        guard.thermal_policy = policy.clone();
        if !policy.enabled && guard.thermal_paused {
            guard.thermal_paused = false;
        }
    }
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    if request.thermal_policy.is_some() {
        // Новая глобальная политика применяется и к уже существующим заданиям:
        // снимаем залипший thermal_hold (например, политику выключили) и
        // пересчитываем flow_decision под актуальные пороги/температуру.
        for job in guard.jobs.values_mut() {
            if is_terminal(job.manifest.state) {
                continue;
            }
            let cleared =
                job.manifest.thermal_hold && !snap.paused && job.manifest.set_thermal_hold(false);
            refresh_flow(job, &snap);
            if cleared {
                let resumed = job.manifest.state == JobState::Running;
                events.push(build_event(
                    job,
                    &snap,
                    Some("Температурная политика обновлена"),
                    resumed,
                ));
            }
        }
    }
    let job_id = resolve_job_id(&mut guard, request.job_id.as_deref())?;

    let photo_settings = request.photo_settings.unwrap_or_default();
    let video_settings = request.video_settings.unwrap_or_default();
    validate_photo_settings(&photo_settings)
        .map_err(|error| FfiError::invalid(error.to_string()))?;
    validate_video_settings(&video_settings)
        .map_err(|error| FfiError::invalid(error.to_string()))?;
    let ffmpeg_path = request
        .ffmpeg_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let mut runner_cfg = None;
    if let Some(ffmpeg) = ffmpeg_path.as_ref() {
        if request.output_root.trim().is_empty() {
            return Err(FfiError::invalid(
                "start_job: для реального раннера нужен output_root",
            ));
        }
        let output_root = PathBuf::from(request.output_root.trim());
        let soc_profile = request
            .soc_info
            .as_ref()
            .map_or(SocProfile::Generic, detect_profile);
        let logical_cores = request
            .soc_info
            .as_ref()
            .map(|info| info.logical_cores)
            .filter(|cores| *cores > 0)
            .or_else(|| {
                request
                    .photo_flow_input
                    .as_ref()
                    .map(|input| input.logical_cores)
                    .filter(|cores| *cores > 0)
            })
            .unwrap_or_else(|| {
                u32::try_from(
                    std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get),
                )
                .unwrap_or(1)
            });
        let mut inputs = Vec::with_capacity(items.len());
        let mut outputs = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let input = input_paths
                .get(index)
                .and_then(|path| path.as_deref())
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    let uri = item.media.uri.trim();
                    (!uri.is_empty() && Path::new(uri).is_file()).then(|| PathBuf::from(uri))
                })
                .ok_or_else(|| {
                    FfiError::invalid(format!(
                        "start_job: для реального раннера нужен локальный вход элемента «{}»",
                        item.media.id
                    ))
                })?;
            if !input.is_file() {
                return Err(FfiError::io(format!(
                    "start_job: вход не найден: {}",
                    input.display()
                )));
            }
            let output = output_root.join(&item.relative_output_path);
            inputs.push(input);
            outputs.push(output);
        }
        runner_cfg = Some(RunnerConfig {
            job_id: job_id.clone(),
            ffmpeg: ffmpeg.clone(),
            photo_settings,
            video_settings,
            soc_profile,
            logical_cores,
            inputs,
            outputs,
        });
    }
    let mut manifest = JobManifest::new(job_id.clone(), request.created_at_ms, items);
    manifest.output_root = request.output_root;
    manifest.start();
    if guard.thermal_paused {
        let _ = manifest.set_thermal_hold(true);
    }
    let mut record = JobRecord {
        manifest,
        run_policy: request.run_policy,
        flow_input: request.photo_flow_input,
        flow_decision: None,
        runner: runner_cfg.as_ref().map(|_| RunnerRuntime::new()),
    };
    refresh_flow(&mut record, &snap);
    let event = build_event(
        &record,
        &snap,
        Some(if record.manifest.state == JobState::Paused {
            "Задание создано; активна температурная пауза"
        } else {
            "Задание зарегистрировано"
        }),
        false,
    );
    events.push(event);
    let response = response_for(&job_id, true, &record);
    guard.jobs.insert(job_id, record);
    drop(guard);
    emit_events(listener, &events);
    if let Some(cfg) = runner_cfg {
        spawn_runner(cfg);
    }
    to_json(&response)
}

fn resolve_job_id(guard: &mut ControlState, requested: Option<&str>) -> Result<String, FfiError> {
    match requested.map(str::trim) {
        Some(id) if !id.is_empty() => {
            if guard.jobs.contains_key(id) {
                return Err(FfiError::invalid(format!(
                    "start_job: задание «{id}» уже существует"
                )));
            }
            Ok(id.to_owned())
        }
        _ => loop {
            guard.next_job_seq += 1;
            let candidate = format!("job-{}", guard.next_job_seq);
            if !guard.jobs.contains_key(&candidate) {
                return Ok(candidate);
            }
        },
    }
}

/// Пользовательская пауза задания (замораживает активные элементы, новые не стартуют).
#[uniffi::export]
pub fn pause_job(job_id: String) -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let job = guard
        .jobs
        .get_mut(&job_id)
        .ok_or_else(|| job_not_found("pause_job", &job_id))?;
    let changed = job.manifest.pause_user();
    let mut events = Vec::new();
    if changed {
        refresh_flow(job, &snap);
        sync_job_processes(job);
        events.push(build_event(job, &snap, Some("Пауза пользователя"), false));
    }
    let response = response_for(&job_id, changed, job);
    drop(guard);
    emit_events(listener, &events);
    to_json(&response)
}

/// Пользовательское возобновление (снимает только пользовательскую паузу).
#[uniffi::export]
pub fn resume_job(job_id: String) -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let job = guard
        .jobs
        .get_mut(&job_id)
        .ok_or_else(|| job_not_found("resume_job", &job_id))?;
    let changed = job.manifest.resume_user();
    let mut events = Vec::new();
    if changed {
        refresh_flow(job, &snap);
        sync_job_processes(job);
        let resumed_running = job.manifest.state == JobState::Running;
        let message = if resumed_running {
            "Возобновлено"
        } else {
            "Пользовательская пауза снята; задание остаётся на температурной паузе"
        };
        events.push(build_event(job, &snap, Some(message), resumed_running));
    }
    let response = response_for(&job_id, changed, job);
    drop(guard);
    emit_events(listener, &events);
    to_json(&response)
}

/// Пользовательская пауза всех заданий.
#[uniffi::export]
pub fn pause_all() -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    let mut jobs = Vec::new();
    for (job_id, job) in &mut guard.jobs {
        let changed = job.manifest.pause_user();
        if changed {
            refresh_flow(job, &snap);
            sync_job_processes(job);
            events.push(build_event(job, &snap, Some("Пауза всех заданий"), false));
        }
        jobs.push(response_for(job_id, changed, job));
    }
    let changed_job_ids = jobs
        .iter()
        .filter(|response| response.changed)
        .map(|response| response.job_id.clone())
        .collect();
    drop(guard);
    emit_events(listener, &events);
    to_json(&BatchResponse {
        changed_job_ids,
        jobs,
    })
}

/// Пользовательское возобновление всех заданий (температурная пауза не снимается).
#[uniffi::export]
pub fn resume_all() -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    let mut jobs = Vec::new();
    for (job_id, job) in &mut guard.jobs {
        let changed = job.manifest.resume_user();
        if changed {
            refresh_flow(job, &snap);
            sync_job_processes(job);
            let resumed_running = job.manifest.state == JobState::Running;
            let message = if resumed_running {
                "Возобновление всех заданий"
            } else {
                "Пользовательская пауза снята; задание остаётся на температурной паузе"
            };
            events.push(build_event(job, &snap, Some(message), resumed_running));
        }
        jobs.push(response_for(job_id, changed, job));
    }
    let changed_job_ids = jobs
        .iter()
        .filter(|response| response.changed)
        .map(|response| response.job_id.clone())
        .collect();
    drop(guard);
    emit_events(listener, &events);
    to_json(&BatchResponse {
        changed_job_ids,
        jobs,
    })
}

/// Отмена задания: незавершённые элементы → `cancelled`.
#[uniffi::export]
pub fn cancel_job(job_id: String) -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let job = guard
        .jobs
        .get_mut(&job_id)
        .ok_or_else(|| job_not_found("cancel_job", &job_id))?;
    let changed = !is_terminal(job.manifest.state);
    let mut events = Vec::new();
    if changed {
        job.manifest.cancel();
        if let Some(runtime) = job.runner.as_ref() {
            runtime.cancel.store(true, Ordering::Relaxed);
            for path in runtime.active_staging.values() {
                cleanup_staging(path);
            }
        }
        refresh_flow(job, &snap);
        sync_job_processes(job);
        events.push(build_event(
            job,
            &snap,
            Some("Отменено пользователем"),
            false,
        ));
    }
    let response = response_for(&job_id, changed, job);
    drop(guard);
    emit_events(listener, &events);
    to_json(&response)
}

/// Смена ступени мощности: применяется к следующему файлу/заданию.
#[uniffi::export]
pub fn set_power_mode(mode: u8) -> Result<String, FfiError> {
    let parsed = PowerMode::from_u8(mode)
        .ok_or_else(|| FfiError::invalid(format!("set_power_mode: ступень {mode} вне 1..=5")))?;
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    let mut jobs = Vec::new();
    for (job_id, job) in &mut guard.jobs {
        if is_terminal(job.manifest.state) {
            jobs.push(response_for(job_id, false, job));
            continue;
        }
        let changed = job.run_policy.power_mode != parsed;
        job.run_policy.power_mode = parsed;
        refresh_flow(job, &snap);
        if changed {
            events.push(build_event(
                job,
                &snap,
                Some("Ступень мощности изменена; применится к следующему файлу"),
                false,
            ));
        }
        jobs.push(response_for(job_id, changed, job));
    }
    let changed_job_ids: Vec<String> = jobs
        .iter()
        .filter(|response| response.changed)
        .map(|response| response.job_id.clone())
        .collect();
    drop(guard);
    emit_events(listener, &events);
    to_json(&json!({
        "power_mode": parsed,
        "number": parsed.number(),
        "changed_job_ids": changed_job_ids,
        "jobs": jobs,
    }))
}

/// Устанавливает температурную политику (валидируется).
#[uniffi::export]
pub fn set_thermal_policy(policy_json: String) -> Result<String, FfiError> {
    let policy: ThermalPolicy = parse_json("set_thermal_policy", &policy_json)?;
    policy
        .validate()
        .map_err(|error| FfiError::invalid(format!("set_thermal_policy: {error}")))?;
    let effective_resume = policy
        .effective_resume_celsius()
        .map_err(|error| FfiError::invalid(error.to_string()))?;

    let mut guard = control_lock();
    guard.thermal_policy = policy.clone();
    if !policy.enabled && guard.thermal_paused {
        guard.thermal_paused = false;
    }
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    let mut changed_job_ids = Vec::new();
    for (job_id, job) in &mut guard.jobs {
        if is_terminal(job.manifest.state) {
            continue;
        }
        let cleared =
            job.manifest.thermal_hold && !snap.paused && job.manifest.set_thermal_hold(false);
        refresh_flow(job, &snap);
        sync_job_processes(job);
        if cleared {
            let resumed = job.manifest.state == JobState::Running;
            events.push(build_event(
                job,
                &snap,
                Some("Температурная политика обновлена"),
                resumed,
            ));
            changed_job_ids.push(job_id.clone());
        }
    }
    drop(guard);
    emit_events(listener, &events);
    to_json(&json!({
        "thermal_policy": policy,
        "effective_resume_celsius": effective_resume,
        "thermal_paused": snap.paused,
        "changed_job_ids": changed_job_ids,
    }))
}

/// Событие температуры (десятые °C): Rust сам решает Pause/Resume/Stay по политике
/// и обновляет флаги заданий (`thermal_hold`), не снимая пользовательскую паузу.
#[uniffi::export]
pub fn thermal_event(temp_tenths: i32) -> Result<String, FfiError> {
    let mut guard = control_lock();
    let effective_resume = guard
        .thermal_policy
        .effective_resume_celsius()
        .map_err(|error| FfiError::invalid(error.to_string()))?;
    let decision = guard
        .thermal_policy
        .decide(guard.thermal_paused, temp_tenths);
    guard.last_temp_tenths = Some(temp_tenths);
    match decision {
        ThermalDecision::Pause => guard.thermal_paused = true,
        ThermalDecision::Resume => guard.thermal_paused = false,
        ThermalDecision::Stay => {}
    }
    // Снимок берётся после обновления температуры/флага, чтобы flow_decision в событии
    // отражал уже новое состояние (иначе после Resume воркеры остались бы 0).
    let snap = snapshot(&guard);
    let listener = guard.listener.clone();
    let mut events = Vec::new();
    let mut changed_job_ids = Vec::new();

    match decision {
        ThermalDecision::Pause => {
            for (job_id, job) in &mut guard.jobs {
                if is_terminal(job.manifest.state) {
                    continue;
                }
                if job.manifest.set_thermal_hold(true) {
                    refresh_flow(job, &snap);
                    sync_job_processes(job);
                    events.push(build_event(job, &snap, Some("Температурная пауза"), false));
                    changed_job_ids.push(job_id.clone());
                } else {
                    refresh_flow(job, &snap);
                    sync_job_processes(job);
                }
            }
        }
        ThermalDecision::Resume => {
            for (job_id, job) in &mut guard.jobs {
                if is_terminal(job.manifest.state) {
                    continue;
                }
                let cleared = job.manifest.set_thermal_hold(false);
                refresh_flow(job, &snap);
                sync_job_processes(job);
                if cleared {
                    let resumed = job.manifest.state == JobState::Running;
                    events.push(build_event(
                        job,
                        &snap,
                        Some("Температурная пауза снята"),
                        resumed,
                    ));
                    changed_job_ids.push(job_id.clone());
                }
            }
        }
        ThermalDecision::Stay => {
            for job in guard.jobs.values_mut() {
                if !is_terminal(job.manifest.state) {
                    refresh_flow(job, &snap);
                }
            }
        }
    }

    let paused = guard.thermal_paused;
    drop(guard);
    emit_events(listener, &events);
    to_json(&json!({
        "decision": decision,
        "thermal_temp_c": temp_tenths as f32 / 10.0,
        "thermal_paused": paused,
        "effective_resume_celsius": effective_resume,
        "changed_job_ids": changed_job_ids,
    }))
}

/// Манифест задания (JSON `JobManifest`).
#[uniffi::export]
pub fn job_manifest(job_id: String) -> Result<String, FfiError> {
    let guard = control_lock();
    let job = guard
        .jobs
        .get(&job_id)
        .ok_or_else(|| job_not_found("job_manifest", &job_id))?;
    to_json(&job.manifest)
}

/// Снимок задания с актуальным `PhotoFlowDecision` (без изменения состояния).
#[uniffi::export]
pub fn job_snapshot(job_id: String) -> Result<String, FfiError> {
    let mut guard = control_lock();
    let snap = snapshot(&guard);
    let job = guard
        .jobs
        .get_mut(&job_id)
        .ok_or_else(|| job_not_found("job_snapshot", &job_id))?;
    refresh_flow(job, &snap);
    let response = response_for(&job_id, false, job);
    to_json(&response)
}

/// Список всех заданий в контроллере.
#[uniffi::export]
pub fn list_jobs() -> Result<String, FfiError> {
    let guard = control_lock();
    let jobs: Vec<JobControlResponse> = guard
        .jobs
        .iter()
        .map(|(job_id, job)| response_for(job_id, false, job))
        .collect();
    to_json(&jobs)
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    let mut guard = control_lock();
    *guard = ControlState::default();
}
