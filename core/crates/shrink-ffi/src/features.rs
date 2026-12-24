//! Дополнения медиа: счётчики «N из M», матрица совместимости, блокировки и probe.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::json;
use shrink_core::model::MediaKind;
use shrink_core::{
    FeatureId, FeaturePlan, FeaturePolicy, MediaItem, OutputProfile, PhotoSettings, VideoSettings,
    resolve_features, resolve_photo_features as core_resolve_photo_features,
    resolve_video_features as core_resolve_video_features, validate_photo_settings,
    validate_video_settings,
};
use shrink_image::ImageError;
use shrink_image::features::probe_photo_features;
use shrink_video::VideoError;
use shrink_video::features::detect_video_features;
use shrink_video::verify::{probe_video, resolve_ffprobe};

use crate::api::{FfiError, parse_json, to_json};

#[derive(Debug, Deserialize)]
struct FeatureSummaryRequest {
    items: Vec<MediaItem>,
    output: OutputProfile,
    #[serde(default)]
    policies: BTreeMap<FeatureId, FeaturePolicy>,
}

#[derive(Debug, Deserialize)]
struct PhotoFeaturesRequest {
    items: Vec<MediaItem>,
    settings: PhotoSettings,
}

#[derive(Debug, Deserialize)]
struct VideoFeaturesRequest {
    items: Vec<MediaItem>,
    settings: VideoSettings,
}

/// Счётчики и план дополнений для заданного выходного профиля.
///
/// Вход: `{items, output, policies?}`; выход: JSON `FeaturePlan`.
#[uniffi::export]
pub fn feature_summary(request_json: String) -> Result<String, FfiError> {
    let request: FeatureSummaryRequest = parse_json("feature_summary", &request_json)?;
    let plan: FeaturePlan = resolve_features(&request.items, &request.output, &request.policies);
    to_json(&plan)
}

/// План дополнений для фото-настроек (учитывает `strip_metadata`/`strip_gps`).
#[uniffi::export]
pub fn resolve_photo_features(request_json: String) -> Result<String, FfiError> {
    let request: PhotoFeaturesRequest = parse_json("resolve_photo_features", &request_json)?;
    validate_photo_settings(&request.settings)?;
    let plan = core_resolve_photo_features(&request.items, &request.settings);
    to_json(&plan)
}

/// План дополнений для видео-настроек.
#[uniffi::export]
pub fn resolve_video_features(request_json: String) -> Result<String, FfiError> {
    let request: VideoFeaturesRequest = parse_json("resolve_video_features", &request_json)?;
    validate_video_settings(&request.settings)?;
    let plan = core_resolve_video_features(&request.items, &request.settings);
    to_json(&plan)
}

#[derive(Debug, Deserialize)]
struct ProbeFeaturesRequest {
    #[serde(default)]
    media_id: Option<String>,
    kind: MediaKind,
    #[serde(default)]
    path: Option<String>,
    /// Файловый дескриптор (например из `ParcelFileDescriptor`); читается как
    /// `/proc/self/fd/<fd>`, дескриптор не закрывается и должен оставаться открытым.
    #[serde(default)]
    fd: Option<i32>,
    /// Подсказка формата для путей без расширения (`/proc/self/fd/N`): `jpg`,
    /// `png`, `avif`, `heic`, `dng`, ... (MIME/расширение из MediaStore).
    #[serde(default)]
    format_hint: Option<String>,
    /// Для видео: путь к ffprobe (если нет — ищется рядом с `ffmpeg_path`/в PATH).
    #[serde(default)]
    ffprobe_path: Option<String>,
    #[serde(default)]
    ffmpeg_path: Option<String>,
}

fn resolve_probe_path(path: Option<&str>, fd: Option<i32>) -> Result<PathBuf, FfiError> {
    if let Some(path) = path
        && !path.trim().is_empty()
    {
        return Ok(PathBuf::from(path));
    }
    if let Some(fd) = fd {
        if fd < 0 {
            return Err(FfiError::invalid("fd должен быть >= 0"));
        }
        #[cfg(unix)]
        {
            return Ok(PathBuf::from(format!("/proc/self/fd/{fd}")));
        }
        #[cfg(not(unix))]
        {
            return Err(FfiError::unsupported(
                "fd probe поддерживается только на unix/Android; передайте path",
            ));
        }
    }
    Err(FfiError::invalid("probe_features: нужен path или fd"))
}

fn map_probe_io(path: &Path, source: std::io::Error) -> FfiError {
    if source.kind() == std::io::ErrorKind::PermissionDenied {
        FfiError::new("permission", format!("{}: {source}", path.display()))
    } else {
        FfiError::io(format!("{}: {source}", path.display()))
    }
}

fn map_probe_image_error(error: ImageError) -> FfiError {
    match error {
        ImageError::Validation(message) | ImageError::FeatureBlocked(message) => {
            FfiError::invalid(message)
        }
        ImageError::Unsupported(message) => FfiError::unsupported(message),
        ImageError::Exec(error) => FfiError::engine(error.to_string()),
        ImageError::Process { code, stderr } => FfiError::engine(format!(
            "ffmpeg завершился с кодом {}: {}",
            code.map_or_else(|| "?".to_owned(), |c| c.to_string()),
            stderr.trim()
        )),
        ImageError::Io { path, source } => map_probe_io(Path::new(&path), source),
        ImageError::EmptyOutput(path) => {
            FfiError::verification(format!("результат отсутствует или пуст: {path}"))
        }
        ImageError::NativeDecode(message) => FfiError::engine(message),
        ImageError::FeatureVerification(message) => FfiError::verification(message),
    }
}

fn map_probe_video_error(error: VideoError) -> FfiError {
    match error {
        VideoError::Validation(message) | VideoError::FeatureBlocked(message) => {
            FfiError::invalid(message)
        }
        VideoError::Exec(error) => FfiError::engine(error.to_string()),
        VideoError::Process { code, stderr } => FfiError::engine(format!(
            "ffmpeg завершился с кодом {}: {}",
            code.map_or_else(|| "?".to_owned(), |c| c.to_string()),
            stderr.trim()
        )),
        VideoError::Io { path, source } => map_probe_io(Path::new(&path), source),
        VideoError::EmptyOutput(path) => {
            FfiError::verification(format!("результат отсутствует или пуст: {path}"))
        }
        VideoError::Verification(message) | VideoError::Unsupported(message) => {
            if message.starts_with("не удалось запустить ffprobe") {
                FfiError::engine(message)
            } else if message.starts_with("неподдерживаемый") {
                FfiError::unsupported(message)
            } else {
                FfiError::verification(message)
            }
        }
    }
}

/// Probe дополнений одного фото/видео файла через путь или fd (шаг 29).
///
/// Вход: `{media_id?, kind: "photo"|"video", path? | fd?, format_hint?,
/// ffprobe_path?, ffmpeg_path?}`. Выход: `{media_id, kind, features: [FeatureId],
/// probe: {...}}`. Ошибки типизированы (`io`/`permission`/`unsupported`/
/// `verification`/`engine`/`invalid_settings`): при ошибке НЕ возвращается
/// пустой список — вызывающий код обязан показать статус ошибки, а не «0 дополнений».
#[uniffi::export]
pub fn probe_features(request_json: String) -> Result<String, FfiError> {
    let request: ProbeFeaturesRequest = parse_json("probe_features", &request_json)?;
    let path = resolve_probe_path(request.path.as_deref(), request.fd)?;
    match request.kind {
        MediaKind::Photo => {
            let report = probe_photo_features(&path, request.format_hint.as_deref())
                .map_err(map_probe_image_error)?;
            let features: Vec<FeatureId> = report.features.iter().copied().collect();
            to_json(&json!({
                "media_id": request.media_id,
                "kind": "photo",
                "features": features,
                "probe": {
                    "format": report.format,
                    "width": report.width,
                    "height": report.height,
                    "ultra_hdr": report.ultra_hdr,
                    "decodable": report.decodable,
                    "alpha": report.alpha,
                    "bit_depth": report.bit_depth,
                    "has_icc_profile": report.has_icc_profile,
                    "auxiliary_images": report.auxiliary_images,
                    "top_level_images": report.top_level_images,
                },
            }))
        }
        MediaKind::Video => {
            let metadata = std::fs::metadata(&path).map_err(|error| map_probe_io(&path, error))?;
            let _ = metadata;
            let ffprobe = if let Some(explicit) = request
                .ffprobe_path
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                PathBuf::from(explicit)
            } else if let Some(ffmpeg) = request
                .ffmpeg_path
                .as_deref()
                .filter(|value| !value.trim().is_empty())
            {
                resolve_ffprobe(Path::new(ffmpeg))
            } else {
                resolve_ffprobe(Path::new(""))
            };
            let probe = probe_video(&ffprobe, &path).map_err(map_probe_video_error)?;
            let features = detect_video_features(&probe);
            let feature_list: Vec<FeatureId> = features.iter().copied().collect();
            let duration_ms = probe
                .duration_s
                .map(|seconds| (seconds * 1000.0).round().max(0.0) as u64);
            to_json(&json!({
                "media_id": request.media_id,
                "kind": "video",
                "features": feature_list,
                "probe": {
                    "format": probe.format_name,
                    "width": probe.width,
                    "height": probe.height,
                    "duration_ms": duration_ms,
                    "video_codec": probe.video_codec,
                    "pix_fmt": probe.pix_fmt,
                    "video_streams": probe.video_streams,
                    "audio_streams": probe.audio_stream_indices.len(),
                    "subtitle_streams": probe.subtitle_stream_indices.len(),
                    "chapters": probe.chapters,
                    "cover_streams": probe.cover_stream_indices.len(),
                },
            }))
        }
    }
}
