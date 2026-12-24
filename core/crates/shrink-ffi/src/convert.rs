//! Однофайловая конвертация фото/видео из Rust-ядра (FFmpeg-путь, без shell).

use serde::Deserialize;
use serde_json::json;
use shrink_core::{PhotoSettings, VideoSettings};
use shrink_image::{ImageError, convert_photo as image_convert_photo};
use shrink_pipeline::SocProfile;
use shrink_video::{VideoError, VideoRunOptions, convert_video as video_convert_video};

use crate::api::{FfiError, parse_json, to_json};

fn default_threads() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
struct ConvertPhotoRequest {
    ffmpeg_path: String,
    input_path: String,
    output_path: String,
    settings: PhotoSettings,
    #[serde(default = "default_threads")]
    threads: u32,
}

#[derive(Debug, Deserialize)]
struct ConvertVideoRequest {
    ffmpeg_path: String,
    input_path: String,
    output_path: String,
    settings: VideoSettings,
    #[serde(default = "default_threads")]
    threads: u32,
    #[serde(default)]
    soc_profile: SocProfile,
    #[serde(default)]
    input_width: u32,
    #[serde(default)]
    input_height: u32,
}

pub(crate) fn map_image_error(error: ImageError) -> FfiError {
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
        ImageError::Io { path, source } => FfiError::io(format!("{path}: {source}")),
        ImageError::EmptyOutput(path) => {
            FfiError::verification(format!("результат отсутствует или пуст: {path}"))
        }
        ImageError::NativeDecode(message) => FfiError::engine(message),
        ImageError::FeatureVerification(message) => FfiError::verification(message),
    }
}

fn map_video_error(error: VideoError) -> FfiError {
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
        VideoError::Io { path, source } => FfiError::io(format!("{path}: {source}")),
        VideoError::EmptyOutput(path) => {
            FfiError::verification(format!("результат отсутствует или пуст: {path}"))
        }
        VideoError::Verification(message) => FfiError::verification(message),
        VideoError::Unsupported(message) => FfiError::unsupported(message),
    }
}

/// Конвертирует одно фото переданным FFmpeg (без shell).
///
/// Вход: `{ffmpeg_path, input_path, output_path, settings: PhotoSettings, threads?}`;
/// выход: `{output, bytes, codec}`. Блокирующий вызов — из фонового потока/FIFO.
#[uniffi::export]
pub fn convert_photo(request_json: String) -> Result<String, FfiError> {
    let request: ConvertPhotoRequest = parse_json("convert_photo", &request_json)?;
    let result = image_convert_photo(
        std::path::Path::new(&request.ffmpeg_path),
        std::path::Path::new(&request.input_path),
        std::path::Path::new(&request.output_path),
        &request.settings,
        request.threads,
    )
    .map_err(map_image_error)?;
    to_json(&json!({
        "output": result.output.to_string_lossy(),
        "bytes": result.bytes,
        "codec": result.codec,
    }))
}

/// Конвертирует одно видео в AV1 через переданный FFmpeg (без shell, без паузы).
///
/// Вход: `{ffmpeg_path, input_path, output_path, settings: VideoSettings, threads?,
/// soc_profile?, input_width?, input_height?}`; выход: `{output, bytes, container, encoder}`.
#[uniffi::export]
pub fn convert_video(request_json: String) -> Result<String, FfiError> {
    let request: ConvertVideoRequest = parse_json("convert_video", &request_json)?;
    let options = VideoRunOptions {
        threads: request.threads.max(1),
        soc_profile: request.soc_profile,
        input_width: request.input_width,
        input_height: request.input_height,
    };
    let result = video_convert_video(
        std::path::Path::new(&request.ffmpeg_path),
        std::path::Path::new(&request.input_path),
        std::path::Path::new(&request.output_path),
        &request.settings,
        &options,
    )
    .map_err(map_video_error)?;
    to_json(&json!({
        "output": result.output.to_string_lossy(),
        "bytes": result.bytes,
        "container": result.container,
        "encoder": result.encoder,
    }))
}
