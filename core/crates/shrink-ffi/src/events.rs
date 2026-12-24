//! События прогресса и callback-интерфейс для Kotlin/CLI.

use serde::{Deserialize, Serialize};
use shrink_pipeline::{
    FeatureStatus, ItemState, JobCounts, JobPhase, JobState, PauseReason, PhotoFlowDecision,
    PowerMode,
};

/// Колбэк событий прогресса. Kotlin реализует интерфейс и получает JSON-документ
/// [`JobEvent`]; вызовы приходят из потока, меняющего состояние задания (не main thread).
#[uniffi::export(rust, foreign)]
pub trait ProgressListener: Send + Sync {
    fn on_event(&self, event_json: String);
}

/// Событие прогресса/состояния задания (JSON, `snake_case`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobEvent {
    pub job_id: String,
    #[serde(default)]
    pub item_id: Option<String>,
    /// Состояние элемента (`ItemState`, включая `paused`).
    #[serde(default)]
    pub state: Option<ItemState>,
    #[serde(default)]
    pub phase: Option<JobPhase>,
    /// Прогресс текущего файла 0.0..=1.0.
    pub progress: f32,
    /// Процент всего задания 0..=100:
    /// `(завершено_файлов + Σ прогресс_активных) / всего_файлов * 100`.
    pub overall_percent: f32,
    pub bytes_written: u64,
    #[serde(default)]
    pub fps: Option<f32>,
    #[serde(default)]
    pub eta_ms: Option<u64>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub feature_statuses: Vec<FeatureStatus>,
    #[serde(default)]
    pub flow_decision: Option<PhotoFlowDecision>,
    pub active_workers: u32,
    pub parallel_workers: u32,
    #[serde(default)]
    pub pause_reason: Option<PauseReason>,
    /// Температура батареи в °C (из десятых долей), если известно.
    #[serde(default)]
    pub thermal_temp_c: Option<f32>,
    /// `true` для события возобновления (пользовательского или после температурной паузы).
    pub resumed: bool,
    #[serde(default)]
    pub power_mode: Option<PowerMode>,
    #[serde(default)]
    pub job_state: Option<JobState>,
    #[serde(default)]
    pub counts: Option<JobCounts>,
}

impl JobEvent {
    #[must_use]
    pub fn new(job_id: impl Into<String>) -> Self {
        Self {
            job_id: job_id.into(),
            item_id: None,
            state: None,
            phase: None,
            progress: 0.0,
            overall_percent: 0.0,
            bytes_written: 0,
            fps: None,
            eta_ms: None,
            message: None,
            feature_statuses: Vec::new(),
            flow_decision: None,
            active_workers: 0,
            parallel_workers: 0,
            pause_reason: None,
            thermal_temp_c: None,
            resumed: false,
            power_mode: None,
            job_state: None,
            counts: None,
        }
    }

    /// Приводит числа к допустимым диапазонам (0..=1, 0..=100, не NaN).
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.progress = if self.progress.is_finite() {
            self.progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.overall_percent = if self.overall_percent.is_finite() {
            self.overall_percent.clamp(0.0, 100.0)
        } else {
            0.0
        };
        self
    }
}

/// Процент задания по манифесту: завершённые файлы + прогресс активных.
/// Суммарный прогресс активных ограничен числом незавершённых файлов
/// (`pending + paused`); до финализации результат округляется вниз и ограничен 99,
/// после финализации — 100 только когда все элементы терминальны.
#[must_use]
pub fn overall_percent(counts: &JobCounts, active_progress_sum: f32, finalized: bool) -> f32 {
    if counts.total == 0 {
        return 0.0;
    }
    let terminal = counts.succeeded + counts.failed + counts.cancelled + counts.interrupted;
    let unfinished = counts.pending + counts.paused;
    let sum = terminal as f32 + active_progress_sum.clamp(0.0, unfinished as f32);
    let percent = (sum / counts.total as f32) * 100.0;
    let percent = if percent.is_finite() { percent } else { 0.0 };
    if finalized {
        if terminal >= counts.total {
            100.0
        } else {
            percent.clamp(0.0, 100.0)
        }
    } else {
        percent.floor().clamp(0.0, 99.0)
    }
}
