//! `shrink-video` — конвертация видео в AV1 через FFmpeg-процесс (без shell).
//!
//! Поддерживает SVT-AV1 (основной) и libaom (резерв), фильтры денойза, deband,
//! резкости, синтез зерна, 10-бит, аудио copy/Opus/AAC, многодорожечность,
//! прогресс через `-progress pipe:1`, паузу/продолжение через `shrink-exec`.

pub mod features;
pub mod hdr;
pub mod matrix;
pub mod metadata_preserve;
pub mod spherical;
pub mod verify;

use std::path::{Path, PathBuf};

use shrink_core::FeaturePlan;
use shrink_core::model::{AudioCodec, BitDepth, Container, VideoEncoder, VideoRate, VideoSettings};
use shrink_core::validation::validate_video_settings;
use shrink_exec::{ExecError, ManagedProcess};
use shrink_pipeline::soc::{SocProfile, svtav1_tuning};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VideoError {
    #[error("некорректные настройки: {0}")]
    Validation(String),
    #[error("ошибка процесса: {0}")]
    Exec(#[from] ExecError),
    #[error("ffmpeg завершился с кодом {code:?}: {stderr}")]
    Process { code: Option<i32>, stderr: String },
    #[error("ошибка файловой системы ({path}): {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("результат отсутствует или пуст: {0}")]
    EmptyOutput(String),
    #[error("post-probe результата не прошёл: {0}")]
    Verification(String),
    #[error("запуск заблокирован политикой дополнений: {0}")]
    FeatureBlocked(String),
    #[error("неподдерживаемый вариант сохранения/удаления дополнения: {0}")]
    Unsupported(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoRunOptions {
    /// Число потоков из PowerMode (минимум 1).
    pub threads: u32,
    pub soc_profile: SocProfile,
    /// Ориентация/разрешение входа для SoC-тюнинга (0 = неизвестно).
    pub input_width: u32,
    pub input_height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoConversionResult {
    pub output: PathBuf,
    pub bytes: u64,
    pub container: Container,
    pub encoder: VideoEncoder,
}

fn push_pair(args: &mut Vec<String>, key: &str, value: impl Into<String>) {
    args.push(key.to_owned());
    args.push(value.into());
}

fn resize_filter(settings: &VideoSettings) -> Option<String> {
    match (settings.resize.width, settings.resize.height) {
        (None, None) => None,
        (Some(w), Some(h)) => Some(format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos"
        )),
        (Some(w), None) => Some(format!("scale={w}:-2:flags=lanczos")),
        (None, Some(h)) => Some(format!("scale=-2:{h}:flags=lanczos")),
    }
}

/// Цепочка фильтров: denoise → deband → sharpen.
#[must_use]
pub fn filter_chain(settings: &VideoSettings) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(scale) = resize_filter(settings) {
        parts.push(scale);
    }
    match settings.denoise {
        1 => parts.push("nlmeans=s=1.0:p=5:r=7".to_owned()),
        2 => parts.push("nlmeans=s=2.0:p=5:r=9".to_owned()),
        3 => parts.push("nlmeans=s=3.0:p=7:r=11".to_owned()),
        _ => {}
    }
    if settings.deband {
        parts.push("deband=1thr=0.02:2thr=0.02:3thr=0.02".to_owned());
    }
    match settings.sharpen {
        1 => parts.push("unsharp=5:5:0.5:5:5:0.0".to_owned()),
        2 => parts.push("unsharp=5:5:0.8:5:5:0.0".to_owned()),
        3 => parts.push("unsharp=7:7:1.0:7:7:0.0".to_owned()),
        _ => {}
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(","))
    }
}

/// Строка `-svtav1-params` из настроек и SoC-тюнинга (или None).
#[must_use]
pub fn svtav1_params(settings: &VideoSettings, options: &VideoRunOptions) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if settings.film_grain > 0 {
        parts.push(format!("film-grain={}", settings.film_grain.min(100)));
        parts.push(format!(
            "film-grain-denoise={}",
            u8::from(settings.film_grain_denoise)
        ));
    }
    let threads = options.threads.max(1);
    if let Some(tuning) = svtav1_tuning(
        options.soc_profile,
        threads,
        options.input_width,
        options.input_height,
    ) {
        parts.push(format!("lp={}", tuning.lp));
        parts.push(format!("pin={}", u8::from(tuning.pin)));
        if let Some(tc) = tuning.tile_columns {
            parts.push(format!("tile-columns={tc}"));
        }
        if let Some(tr) = tuning.tile_rows {
            parts.push(format!("tile-rows={tr}"));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(":"))
    }
}

fn container_format(container: Container) -> &'static str {
    match container {
        Container::Mp4 => "mp4",
        Container::Mkv => "matroska",
        Container::Webm => "webm",
    }
}

/// Собирает аргументы FFmpeg для видео-конвертации (без shell).
pub fn build_video_args(
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    options: &VideoRunOptions,
) -> Result<Vec<String>, VideoError> {
    build_video_args_internal(input, output, settings, options, None)
}

fn build_video_args_planned(
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    options: &VideoRunOptions,
    probe: &verify::VideoProbe,
    plan: &FeaturePlan,
) -> Result<Vec<String>, VideoError> {
    build_video_args_internal(input, output, settings, options, Some((probe, plan)))
}

fn build_video_args_internal(
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    options: &VideoRunOptions,
    feature_ctx: Option<(&verify::VideoProbe, &FeaturePlan)>,
) -> Result<Vec<String>, VideoError> {
    validate_video_settings(settings).map_err(|e| VideoError::Validation(e.to_string()))?;
    if let Some((probe, plan)) = feature_ctx {
        metadata_preserve::validate_capabilities(plan, settings, probe)?;
    }
    let threads = options.threads.max(1);
    let mut args: Vec<String> = vec![
        "-hide_banner".to_owned(),
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-progress".to_owned(),
        "pipe:1".to_owned(),
        "-nostats".to_owned(),
    ];
    args.push("-i".to_owned());
    args.push(input.to_string_lossy().into_owned());

    if let Some(chain) = filter_chain(settings) {
        push_pair(&mut args, "-vf", chain);
    }
    if let Some((probe, plan)) = feature_ctx {
        metadata_preserve::append_mapping_args(&mut args, settings, probe, plan);
    } else {
        push_pair(&mut args, "-map", "0:v:0");
        push_pair(&mut args, "-map", "0:a?");
        if matches!(settings.container, Container::Mkv | Container::Mp4) {
            push_pair(&mut args, "-map", "0:s?");
            if matches!(settings.container, Container::Mkv) {
                push_pair(&mut args, "-c:s", "copy");
            } else {
                push_pair(&mut args, "-c:s", "mov_text");
            }
        }
        push_pair(&mut args, "-map_chapters", "0");
        push_pair(&mut args, "-map_metadata", "0");
    }

    match settings.audio.codec {
        AudioCodec::Copy => push_pair(&mut args, "-c:a", "copy"),
        AudioCodec::Opus => {
            push_pair(&mut args, "-c:a", "libopus");
            push_pair(
                &mut args,
                "-b:a",
                format!("{}k", settings.audio.bitrate_kbps),
            );
        }
        AudioCodec::Aac => {
            push_pair(&mut args, "-c:a", "aac");
            push_pair(
                &mut args,
                "-b:a",
                format!("{}k", settings.audio.bitrate_kbps),
            );
        }
    }

    push_pair(&mut args, "-threads", threads.to_string());
    push_pair(&mut args, "-filter_threads", threads.to_string());
    push_pair(&mut args, "-filter_complex_threads", threads.to_string());

    match settings.encoder {
        VideoEncoder::SvtAv1 => {
            push_pair(&mut args, "-c:v", "libsvtav1");
            push_pair(&mut args, "-preset", settings.preset.to_string());
            match settings.rate {
                VideoRate::Crf { crf } => {
                    push_pair(&mut args, "-crf", crf.to_string());
                }
                VideoRate::TargetBitrate { kbps } => {
                    push_pair(&mut args, "-b:v", format!("{kbps}k"));
                }
            }
            if let Some(params) = svtav1_params(settings, options) {
                push_pair(&mut args, "-svtav1-params", params);
            }
        }
        VideoEncoder::AomAv1 => {
            push_pair(&mut args, "-c:v", "libaom-av1");
            push_pair(&mut args, "-cpu-used", settings.preset.min(8).to_string());
            push_pair(&mut args, "-row-mt", "1");
            match settings.rate {
                VideoRate::Crf { crf } => {
                    push_pair(&mut args, "-crf", crf.to_string());
                    push_pair(&mut args, "-b:v", "0");
                }
                VideoRate::TargetBitrate { kbps } => {
                    push_pair(&mut args, "-b:v", format!("{kbps}k"));
                }
            }
        }
    }

    push_pair(
        &mut args,
        "-pix_fmt",
        match settings.bit_depth {
            BitDepth::Ten => "yuv420p10le",
            BitDepth::Eight => "yuv420p",
        },
    );

    if let Some((probe, plan)) = feature_ctx {
        metadata_preserve::append_stream_overrides(&mut args, settings, probe, plan);
    }

    if matches!(settings.container, Container::Mp4) {
        push_pair(&mut args, "-movflags", "+faststart");
    }
    push_pair(&mut args, "-f", container_format(settings.container));
    args.push(output.to_string_lossy().into_owned());
    Ok(args)
}

/// Запускает FFmpeg как управляемый процесс (для паузы/чтения прогресса).
/// Перед запуском проверяет ffprobe-план дополнений (блокировка Incompatible+Preserve).
pub fn spawn_video(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    options: &VideoRunOptions,
) -> Result<ManagedProcess, VideoError> {
    validate_video_settings(settings).map_err(|e| VideoError::Validation(e.to_string()))?;
    let ffprobe = verify::resolve_ffprobe(ffmpeg);
    let probe = verify::probe_video(&ffprobe, input)?;
    let plan = features::plan_video(&probe, settings)?;
    let args = build_video_args_planned(input, output, settings, options, &probe, &plan)?;
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|source| VideoError::Io {
            path: parent.to_string_lossy().into_owned(),
            source,
        })?;
    }
    Ok(ManagedProcess::spawn(ffmpeg, &args)?)
}

/// Дожидается завершения процесса и проверяет выход.
pub fn finish_video(
    process: &mut ManagedProcess,
    output: &Path,
    container: Container,
    encoder: VideoEncoder,
) -> Result<VideoConversionResult, VideoError> {
    let outcome = process.wait()?;
    if !outcome.success {
        return Err(VideoError::Process {
            code: outcome.code,
            stderr: outcome.stderr_tail,
        });
    }
    let metadata = std::fs::metadata(output).map_err(|source| VideoError::Io {
        path: output.to_string_lossy().into_owned(),
        source,
    })?;
    if metadata.len() == 0 {
        return Err(VideoError::EmptyOutput(
            output.to_string_lossy().into_owned(),
        ));
    }
    Ok(VideoConversionResult {
        output: output.to_path_buf(),
        bytes: metadata.len(),
        container,
        encoder,
    })
}

/// Полный цикл конвертации одного видео (без паузы) с post-probe через ffprobe.
pub fn convert_video(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    options: &VideoRunOptions,
) -> Result<VideoConversionResult, VideoError> {
    let mut process = spawn_video(ffmpeg, input, output, settings, options)?;
    let result = finish_video(&mut process, output, settings.container, settings.encoder)?;
    verify::verify_video_output(ffmpeg, input, output, settings)?;
    Ok(result)
}

/// Накопительный парсер строк `-progress pipe:1`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FfmpegProgress {
    pub frame: Option<u64>,
    pub fps: Option<f32>,
    pub out_time_us: Option<u64>,
    pub speed: Option<f32>,
    pub finished: bool,
}

impl FfmpegProgress {
    /// Обрабатывает одну строку; возвращает `true` при завершении блока (`progress=...`).
    pub fn apply_line(&mut self, line: &str) -> bool {
        let Some((key, value)) = line.split_once('=') else {
            return false;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "frame" => self.frame = value.parse().ok(),
            "fps" => self.fps = value.parse().ok(),
            "out_time_us" | "out_time_ms" => {
                if value != "N/A" {
                    self.out_time_us = value.parse().ok();
                }
            }
            "speed" => {
                if let Some(v) = value.strip_suffix('x') {
                    self.speed = v.trim().parse().ok();
                }
            }
            "progress" => {
                self.finished = value == "end";
                return true;
            }
            _ => {}
        }
        false
    }

    /// Доля 0..=1 по длительности (микросекунды).
    #[must_use]
    pub fn fraction(&self, duration_us: u64) -> f32 {
        if duration_us == 0 {
            return 0.0;
        }
        let done = self.out_time_us.unwrap_or(0) as f32;
        (done / duration_us as f32).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::model::AudioSettings;
    use shrink_core::presets::{VideoPresetId, video_preset};
    use shrink_core::validation::ValidationError;

    fn opts() -> VideoRunOptions {
        VideoRunOptions {
            threads: 4,
            soc_profile: SocProfile::Generic,
            input_width: 1920,
            input_height: 1080,
        }
    }

    #[test]
    fn film_archive_args_include_filters_grain_ten_bit_and_audio_copy() {
        let s = video_preset(VideoPresetId::FilmArchive);
        let args =
            build_video_args(Path::new("in.mkv"), Path::new("out.mp4"), &s, &opts()).unwrap();
        assert!(args.windows(2).any(|w| w == ["-c:v", "libsvtav1"]));
        assert!(args.windows(2).any(|w| w == ["-pix_fmt", "yuv420p10le"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "copy"]));
        let vf = args
            .windows(2)
            .find(|w| w[0] == "-vf")
            .map(|w| w[1].clone())
            .unwrap();
        assert!(vf.contains("nlmeans"));
        assert!(vf.contains("deband"));
        assert!(vf.contains("unsharp"));
        let params = args
            .windows(2)
            .find(|w| w[0] == "-svtav1-params")
            .map(|w| w[1].clone())
            .unwrap();
        assert!(params.contains("film-grain=12"));
        assert!(params.contains("film-grain-denoise=0"));
        assert!(args.windows(2).any(|w| w == ["-f", "mp4"]));
        assert!(args.windows(2).any(|w| w == ["-threads", "4"]));
        assert!(args.windows(2).any(|w| w == ["-filter_threads", "4"]));
    }

    #[test]
    fn soc_tuning_adds_lp_pin_tiles_only_for_soc_profiles() {
        let s = video_preset(VideoPresetId::Balanced);
        let mut o = opts();
        o.input_width = 3840;
        o.input_height = 2160;
        let generic = build_video_args(Path::new("in.mp4"), Path::new("out.mp4"), &s, &o).unwrap();
        if let Some(pos) = generic.iter().position(|a| a == "-svtav1-params") {
            let params = &generic[pos + 1];
            assert!(
                !params.contains("lp="),
                "generic не должен получать SoC lp: {params}"
            );
            assert!(
                !params.contains("pin="),
                "generic не должен получать SoC pin: {params}"
            );
            assert!(
                !params.contains("tile-"),
                "generic не должен получать SoC tiles: {params}"
            );
        }

        o.soc_profile = SocProfile::Snapdragon8Elite;
        let elite = build_video_args(Path::new("in.mp4"), Path::new("out.mp4"), &s, &o).unwrap();
        let params = elite
            .windows(2)
            .find(|w| w[0] == "-svtav1-params")
            .map(|w| w[1].clone())
            .unwrap();
        assert!(params.contains("lp=4"));
        assert!(params.contains("pin=1"));
        assert!(params.contains("tile-columns=1"));
        assert!(params.contains("tile-rows=1"));
    }

    #[test]
    fn libaom_target_bitrate_and_resize_args() {
        let s = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            container: Container::Mkv,
            rate: VideoRate::TargetBitrate { kbps: 900 },
            preset: 5,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 96,
            },
            resize: shrink_core::Resize {
                width: Some(1280),
                height: Some(720),
            },
            ..VideoSettings::default()
        };
        let args =
            build_video_args(Path::new("in.webm"), Path::new("out.mkv"), &s, &opts()).unwrap();
        assert!(args.windows(2).any(|w| w == ["-c:v", "libaom-av1"]));
        assert!(args.windows(2).any(|w| w == ["-cpu-used", "5"]));
        assert!(args.windows(2).any(|w| w == ["-b:v", "900k"]));
        assert!(args.windows(2).any(|w| w == ["-row-mt", "1"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "libopus"]));
        assert!(args.windows(2).any(|w| w == ["-b:a", "96k"]));
        assert!(args.windows(2).any(|w| w == ["-f", "matroska"]));
        assert!(
            args.iter()
                .any(|a| a.contains("scale=1280:720:force_original_aspect_ratio=decrease"))
        );
    }

    #[test]
    fn webm_validation_rejects_copy_audio() {
        let s = VideoSettings {
            container: Container::Webm,
            ..VideoSettings::default()
        };
        let err = build_video_args(Path::new("a"), Path::new("b"), &s, &opts()).unwrap_err();
        assert!(matches!(err, VideoError::Validation(_)));
        assert!(err.to_string().contains("WebM"));
    }

    #[test]
    fn invalid_crf_returns_validation_error() {
        let s = VideoSettings {
            rate: VideoRate::Crf { crf: 70 },
            ..VideoSettings::default()
        };
        let err = build_video_args(Path::new("a"), Path::new("b"), &s, &opts()).unwrap_err();
        match err {
            VideoError::Validation(_) => {}
            other => panic!("ожидалась ошибка валидации: {other}"),
        }
        let bad = VideoSettings {
            denoise: 9,
            ..VideoSettings::default()
        };
        assert!(
            validate_video_settings(&bad).is_err_and(|e: ValidationError| e.field == "denoise")
        );
    }

    #[test]
    fn progress_parser_accumulates_fields() {
        let mut p = FfmpegProgress::default();
        assert!(!p.apply_line("frame=12"));
        assert!(!p.apply_line("fps=24.0"));
        assert!(!p.apply_line("out_time_us=5000000"));
        assert!(!p.apply_line("speed=1.50x"));
        assert!(p.apply_line("progress=continue"));
        assert!(!p.finished);
        assert_eq!(p.frame, Some(12));
        assert_eq!(p.fps, Some(24.0));
        assert_eq!(p.out_time_us, Some(5_000_000));
        assert_eq!(p.speed, Some(1.5));
        assert!((p.fraction(10_000_000) - 0.5).abs() < 1e-6);
        assert!(p.apply_line("progress=end"));
        assert!(p.finished);
        assert_eq!(p.fraction(0), 0.0);
        assert!(!p.apply_line("мусор"));
    }

    #[test]
    fn filter_chain_order_and_options() {
        let s = VideoSettings {
            denoise: 1,
            deband: true,
            sharpen: 2,
            ..VideoSettings::default()
        };
        let chain = filter_chain(&s).unwrap();
        let d = chain.find("nlmeans").unwrap();
        let db = chain.find("deband").unwrap();
        let sh = chain.find("unsharp").unwrap();
        assert!(d < db && db < sh, "порядок denoise→deband→sharpen: {chain}");
        let empty = VideoSettings {
            denoise: 0,
            deband: false,
            sharpen: 0,
            ..VideoSettings::default()
        };
        assert!(filter_chain(&empty).is_none());
    }
}
