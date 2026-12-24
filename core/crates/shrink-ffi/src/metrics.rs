//! FFI-обёртка метрик «до/после» (шаг 44): PSNR/SSIM через `shrink-image::metrics`.

use serde::Deserialize;

use crate::api::{FfiError, parse_json, to_json};
use crate::convert::map_image_error;

fn default_max_dim() -> u32 {
    shrink_image::metrics::default_max_dim()
}

#[derive(Debug, Deserialize)]
struct CompareMetricsRequest {
    ffmpeg_path: String,
    input_a: String,
    input_b: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default = "default_max_dim")]
    max_dim: u32,
}

fn default_kind() -> String {
    "photo".to_owned()
}

/// Считает PSNR/SSIM/MAD для пары файлов (фото или первый кадр видео).
///
/// Вход: `{ffmpeg_path, input_a, input_b, kind?: "photo"|"video", width?, height?, max_dim?}`;
/// выход: `{width, height, psnr_db (null = ∞), ssim, mean_abs_diff, identical, compared_pixels}`.
#[uniffi::export]
pub fn compare_metrics(request_json: String) -> Result<String, FfiError> {
    let request: CompareMetricsRequest = parse_json("compare_metrics", &request_json)?;
    if !matches!(request.kind.as_str(), "photo" | "video") {
        return Err(FfiError::invalid(format!(
            "compare_metrics: kind должен быть photo или video, получено '{}'",
            request.kind
        )));
    }
    let width_height = match (request.width, request.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some((w, h)),
        (None, None) => None,
        _ => {
            return Err(FfiError::invalid(
                "compare_metrics: width и height должны быть заданы вместе и быть > 0",
            ));
        }
    };
    let report = shrink_image::metrics::compare_files(
        std::path::Path::new(&request.ffmpeg_path),
        std::path::Path::new(&request.input_a),
        std::path::Path::new(&request.input_b),
        width_height,
        request.max_dim,
    )
    .map_err(map_image_error)?;
    to_json(&report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_metrics_rejects_bad_json_and_kind() {
        let err = compare_metrics("{bad".to_owned()).expect_err("bad json");
        assert_eq!(err.code(), "invalid_settings");
        let bad_kind = serde_json::json!({
            "ffmpeg_path": "/nonexistent/ffmpeg",
            "input_a": "a.jpg",
            "input_b": "b.jpg",
            "kind": "audio"
        })
        .to_string();
        let err = compare_metrics(bad_kind).expect_err("bad kind");
        assert_eq!(err.code(), "invalid_settings");
        let partial_size = serde_json::json!({
            "ffmpeg_path": "/nonexistent/ffmpeg",
            "input_a": "a.jpg",
            "input_b": "b.jpg",
            "width": 64
        })
        .to_string();
        let err = compare_metrics(partial_size).expect_err("partial size");
        assert_eq!(err.code(), "invalid_settings");
    }
}
