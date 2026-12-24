//! Базовые FFI-функции ядра, прогноз размера/preflight и типизированные ошибки.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use shrink_core::{
    FFI_SCHEMA_VERSION, MediaItem, PhotoSettings, ValidationError, VideoSettings,
    core_version as core_version_str, validate_photo_settings, validate_video_settings,
};
use std::sync::{OnceLock, RwLock};

use shrink_estimate::{
    Calibration, EstimateTarget, estimate_selection_photo_with_calibration,
    estimate_selection_video_with_calibration, preflight_with_calibration,
};
use thiserror::Error;

/// Типизированная ошибка FFI. Коды — из `docs/ffi-contract.md`
/// (`invalid_settings`, `unsupported`, `incompatible_features`, `permission`,
/// `not_enough_space`, `engine`, `verification`, `cancelled`, `io`).
#[derive(Debug, Error, uniffi::Error)]
pub enum FfiError {
    // Поле называется `detail`, а не `message`: UniFFI генерирует в Kotlin
    // `override val message` для Throwable, и поле `message` дало бы redeclaration.
    #[error("{code}: {detail}")]
    Failure { code: String, detail: String },
}

impl FfiError {
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Failure {
            code: code.into(),
            detail: message.into(),
        }
    }

    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::Failure { code, .. } => code,
        }
    }

    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::Failure { detail, .. } => detail,
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_settings", message)
    }

    pub(crate) fn unsupported(message: impl Into<String>) -> Self {
        Self::new("unsupported", message)
    }

    pub(crate) fn engine(message: impl Into<String>) -> Self {
        Self::new("engine", message)
    }

    pub(crate) fn verification(message: impl Into<String>) -> Self {
        Self::new("verification", message)
    }

    pub(crate) fn io(message: impl Into<String>) -> Self {
        Self::new("io", message)
    }
}

impl From<ValidationError> for FfiError {
    fn from(error: ValidationError) -> Self {
        Self::invalid(error.to_string())
    }
}

pub(crate) fn parse_json<T: DeserializeOwned>(label: &str, input: &str) -> Result<T, FfiError> {
    serde_json::from_str(input)
        .map_err(|error| FfiError::invalid(format!("{label}: некорректный JSON: {error}")))
}

pub(crate) fn to_json<T: Serialize>(value: &T) -> Result<String, FfiError> {
    serde_json::to_string(value)
        .map_err(|error| FfiError::engine(format!("сериализация JSON: {error}")))
}

static CALIBRATION: OnceLock<RwLock<Option<Calibration>>> = OnceLock::new();

fn calibration_lock() -> &'static RwLock<Option<Calibration>> {
    CALIBRATION.get_or_init(|| RwLock::new(None))
}

fn calibration_snapshot() -> Calibration {
    calibration_lock()
        .read()
        .map_or_else(|poison| poison.into_inner().clone(), |guard| guard.clone())
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) static TEST_STATE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn test_state_lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_STATE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Загружает калибровочные таблицы (`Calibration` или отчёт `CalibrationReport` с полем
/// `calibration`) в глобальное состояние FFI; `estimate_photo`/`estimate_video`/`preflight`
/// начинают использовать их немедленно. Ошибки схемы/значений → `invalid_settings`.
#[uniffi::export]
pub fn load_calibration(calibration_json: String) -> Result<String, FfiError> {
    let value: serde_json::Value = serde_json::from_str(&calibration_json).map_err(|error| {
        FfiError::invalid(format!("load_calibration: некорректный JSON: {error}"))
    })?;
    let payload = value.get("calibration").cloned().unwrap_or(value);
    let calibration: Calibration = serde_json::from_value(payload).map_err(|error| {
        FfiError::invalid(format!(
            "load_calibration: некорректная калибровка: {error}"
        ))
    })?;
    calibration
        .validate()
        .map_err(|error| FfiError::invalid(format!("load_calibration: {error}")))?;
    *calibration_lock()
        .write()
        .map_err(|_| FfiError::invalid("load_calibration: блокировка состояния повреждена"))? =
        Some(calibration.clone());
    to_json(&serde_json::json!({
        "calibrated": true,
        "schema_version": calibration.schema_version,
        "samples": calibration.samples,
        "crf_base_ratio": calibration.crf_base_ratio,
        "photo_multiplier": calibration.photo_multiplier,
        "photo_codecs": calibration.photo_codec_multipliers.keys().collect::<Vec<_>>(),
        "video_corrections": calibration.video_corrections.len(),
    }))
}

/// Текущее состояние калибровки (для UI/диагностики).
#[uniffi::export]
pub fn calibration_info() -> Result<String, FfiError> {
    let guard = calibration_lock()
        .read()
        .map_err(|_| FfiError::invalid("calibration_info: блокировка состояния повреждена"))?;
    let calibrated = guard.is_some();
    let calibration = guard.clone().unwrap_or_default();
    to_json(&serde_json::json!({
        "calibrated": calibrated,
        "schema_version": calibration.schema_version,
        "samples": calibration.samples,
        "crf_base_ratio": calibration.crf_base_ratio,
        "photo_multiplier": calibration.photo_multiplier,
        "photo_codecs": calibration.photo_codec_multipliers.keys().collect::<Vec<_>>(),
        "video_corrections": calibration.video_corrections.len(),
    }))
}

/// Сбрасывает загруженную калибровку к дефолтной эвристике (`calibrated=false`).
#[uniffi::export]
pub fn clear_calibration() -> Result<String, FfiError> {
    *calibration_lock()
        .write()
        .map_err(|_| FfiError::invalid("clear_calibration: блокировка состояния повреждена"))? =
        None;
    calibration_info()
}

/// Семантическая версия Rust-ядра (smoke-тест FFI и экран «О приложении»).
#[uniffi::export]
pub fn core_version() -> String {
    core_version_str().to_owned()
}

/// Версия схемы FFI-контракта (`docs/ffi-contract.md`).
#[uniffi::export]
pub fn ffi_schema_version() -> u32 {
    FFI_SCHEMA_VERSION
}

#[derive(Debug, Deserialize)]
struct PhotoEstimateRequest {
    items: Vec<MediaItem>,
    settings: PhotoSettings,
}

#[derive(Debug, Deserialize)]
struct VideoEstimateRequest {
    items: Vec<MediaItem>,
    settings: VideoSettings,
}

#[derive(Debug, Deserialize)]
struct PreflightRequest {
    items: Vec<MediaItem>,
    target: EstimateTarget,
    free_bytes: u64,
    #[serde(default)]
    reserve_bytes: u64,
}

/// Прогноз размера выбранных фото: JSON `{items, settings}` → JSON `SelectionEstimate`.
#[uniffi::export]
pub fn estimate_photo(request_json: String) -> Result<String, FfiError> {
    let request: PhotoEstimateRequest = parse_json("estimate_photo", &request_json)?;
    validate_photo_settings(&request.settings)?;
    let estimate = estimate_selection_photo_with_calibration(
        &request.items,
        &request.settings,
        &calibration_snapshot(),
    );
    to_json(&estimate)
}

/// Прогноз размера выбранных видео: JSON `{items, settings}` → JSON `SelectionEstimate`.
#[uniffi::export]
pub fn estimate_video(request_json: String) -> Result<String, FfiError> {
    let request: VideoEstimateRequest = parse_json("estimate_video", &request_json)?;
    validate_video_settings(&request.settings)?;
    let estimate = estimate_selection_video_with_calibration(
        &request.items,
        &request.settings,
        &calibration_snapshot(),
    );
    to_json(&estimate)
}

/// Preflight: JSON `{items, target, free_bytes, reserve_bytes}` → JSON `Preflight`.
#[uniffi::export]
pub fn preflight(request_json: String) -> Result<String, FfiError> {
    let request: PreflightRequest = parse_json("preflight", &request_json)?;
    let result = preflight_with_calibration(
        &request.items,
        &request.target,
        request.free_bytes,
        request.reserve_bytes,
        &calibration_snapshot(),
    )?;
    to_json(&result)
}

/// Версии слинкованных нативных image-библиотек (шаг 12.1).
///
/// Выход: JSON `{linked: true, libheif, libde265, libavif, libraw, libaom,
/// ultrahdr_encoder_ok}`. Если библиотеки не собраны/не слинкованы —
/// типизированная ошибка `unsupported` (без имитации).
#[uniffi::export]
pub fn native_image_libs_versions() -> Result<String, FfiError> {
    let Some(versions) = shrink_native::linked_versions() else {
        return Err(FfiError::unsupported(
            "нативные image-libs не слинкованы: соберите native/scripts/build-image-libs.sh",
        ));
    };
    to_json(&serde_json::json!({
        "linked": true,
        "libheif": versions.libheif,
        "libde265": versions.libde265,
        "libavif": versions.libavif,
        "libraw": versions.libraw,
        "libaom": versions.libaom,
        "ultrahdr_encoder_ok": versions.ultrahdr_encoder_ok,
    }))
}

#[derive(Debug, Deserialize)]
struct NativeImageProbeRequest {
    path: String,
}

#[derive(Debug, Deserialize)]
struct NativeImageDecodeRequest {
    input_path: String,
    output_path: String,
    #[serde(default = "default_native_max_pixels")]
    max_pixels: u64,
}

fn default_native_max_pixels() -> u64 {
    100_000_000
}

fn map_native_image_error(error: shrink_native::NativeImageError) -> FfiError {
    use shrink_native::NativeImageError as E;
    match error {
        E::Unsupported(message) => FfiError::unsupported(message),
        E::InvalidInput(message) | E::TooLarge(message) => FfiError::invalid(message),
        E::Io(message) => FfiError::io(message),
        E::Decode(message) => FfiError::engine(message),
    }
}

/// Probe JPEG/HEIC/HEIF/AVIF/RAW нативными библиотеками (шаг 12.2).
///
/// Вход: `{path}`; выход: JSON `{format, width, height, ultra_hdr, decodable}`.
/// JPEG probe определяет Ultra HDR (libultrahdr), HEIC/HEIF/AVIF — размеры через libheif,
/// RAW — размеры через LibRaw; ошибки типизированы (`unsupported`/`invalid_settings`/`io`/`engine`).
#[uniffi::export]
pub fn native_image_probe(request_json: String) -> Result<String, FfiError> {
    let request: NativeImageProbeRequest = parse_json("native_image_probe", &request_json)?;
    let info = shrink_native::probe_path(std::path::Path::new(&request.path))
        .map_err(map_native_image_error)?;
    to_json(&serde_json::json!({
        "format": info.format.as_str(),
        "width": info.width,
        "height": info.height,
        "ultra_hdr": info.ultra_hdr,
        "decodable": info.decodable,
    }))
}

/// Декодирует AVIF/HEIC/HEIF/RAW в промежуточный PAM (RGB/RGBA 8-бит) для FFmpeg-конвейера.
///
/// Вход: `{input_path, output_path, max_pixels? (по умолчанию 100_000_000)}`;
/// выход: JSON `{format, width, height, bytes_written, rgba, output_path}`.
#[uniffi::export]
pub fn native_image_decode_to_pam(request_json: String) -> Result<String, FfiError> {
    let request: NativeImageDecodeRequest =
        parse_json("native_image_decode_to_pam", &request_json)?;
    let info = shrink_native::decode_to_pam_file(
        std::path::Path::new(&request.input_path),
        std::path::Path::new(&request.output_path),
        request.max_pixels,
    )
    .map_err(map_native_image_error)?;
    to_json(&serde_json::json!({
        "format": info.format.as_str(),
        "width": info.width,
        "height": info.height,
        "bytes_written": info.bytes_written,
        "rgba": info.rgba,
        "output_path": request.output_path,
    }))
}

#[cfg(test)]
mod calibration_tests {
    use super::*;

    fn photo_item() -> serde_json::Value {
        serde_json::json!({
            "id": "p1",
            "kind": "photo",
            "display_name": "p1.png",
            "folder": "Pictures",
            "bucket": "Pictures",
            "size_bytes": 4_000_000u64,
            "width": 4000,
            "height": 3000,
            "mime": "image/png",
            "format": "png"
        })
    }

    #[test]
    fn load_calibration_accepts_report_and_changes_estimates() {
        let _guard = test_state_lock();
        let _ = clear_calibration();
        let default_request = serde_json::json!({
            "items": [photo_item()],
            "settings": {"codec": "jxl", "quality": 90}
        });
        let baseline: serde_json::Value =
            serde_json::from_str(&estimate_photo(default_request.to_string()).unwrap()).unwrap();
        let base_expected = baseline["total_expected_bytes"].as_u64().unwrap();

        let report = serde_json::json!({
            "schema_version": 1,
            "calibration": {
                "schema_version": 1,
                "crf_base_ratio": 0.55,
                "photo_multiplier": 1.0,
                "photo_codec_multipliers": {"jxl": 2.0},
                "photo_codec_low_multipliers": {"jxl": 1.5},
                "photo_codec_high_multipliers": {"jxl": 2.5},
                "video_corrections": {"crf:28": 0.8},
                "samples": 20
            }
        });
        let loaded: serde_json::Value =
            serde_json::from_str(&load_calibration(report.to_string()).unwrap()).unwrap();
        assert_eq!(loaded["calibrated"], true);
        assert_eq!(loaded["samples"], 20);
        assert_eq!(loaded["photo_codecs"][0], "jxl");

        let calibrated: serde_json::Value =
            serde_json::from_str(&estimate_photo(default_request.to_string()).unwrap()).unwrap();
        let cal_expected = calibrated["total_expected_bytes"].as_u64().unwrap();
        assert!(
            cal_expected > base_expected,
            "калибровка должна влиять на прогноз: {cal_expected} vs {base_expected}"
        );
        assert!(calibrated["total_high_bytes"].as_u64().unwrap() >= cal_expected);

        // Видео также использует загруженную поправку crf:N.
        let video_request = serde_json::json!({
            "items": [{
                "id": "v1", "kind": "video", "display_name": "v1.mp4", "folder": "Movies",
                "bucket": "Movies", "size_bytes": 10_000_000u64, "width": 1920, "height": 1080,
                "duration_ms": 5000u64, "mime": "video/mp4", "format": "mp4"
            }],
            "settings": {"encoder": "svt_av1", "container": "mp4", "rate": {"mode": "crf", "crf": 28}}
        });
        let video: serde_json::Value =
            serde_json::from_str(&estimate_video(video_request.to_string()).unwrap()).unwrap();
        assert!(video["total_expected_bytes"].as_u64().unwrap() > 0);

        let info: serde_json::Value = serde_json::from_str(&calibration_info().unwrap()).unwrap();
        assert_eq!(info["calibrated"], true);
        let cleared: serde_json::Value =
            serde_json::from_str(&clear_calibration().unwrap()).unwrap();
        assert_eq!(cleared["calibrated"], false);
        let reset: serde_json::Value =
            serde_json::from_str(&estimate_photo(default_request.to_string()).unwrap()).unwrap();
        assert_eq!(
            reset["total_expected_bytes"].as_u64().unwrap(),
            base_expected
        );
    }

    #[test]
    fn load_calibration_rejects_invalid_schema_and_json() {
        let _guard = test_state_lock();
        let _ = clear_calibration();
        let bad_schema = serde_json::json!({"schema_version": 99, "samples": 1});
        let err = load_calibration(bad_schema.to_string()).expect_err("schema 99");
        assert_eq!(err.code(), "invalid_settings");
        assert!(load_calibration("{bad".to_owned()).is_err());
        let invalid_value = serde_json::json!({"schema_version": 1, "photo_multiplier": -1.0});
        assert_eq!(
            load_calibration(invalid_value.to_string())
                .expect_err("negative")
                .code(),
            "invalid_settings"
        );
        let info: serde_json::Value = serde_json::from_str(&calibration_info().unwrap()).unwrap();
        assert_eq!(info["calibrated"], false);
    }
}
