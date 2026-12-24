//! Раскладка результатов (`MirrorSource`/`Flat`/`ByMediaType`/`CustomRules`).

use shrink_pipeline::{LayoutRequest, plan_layout as pipeline_plan_layout};

use crate::api::{FfiError, parse_json, to_json};

/// Планирует раскладку файлов и дерево папок.
///
/// Вход: JSON `LayoutRequest` (`items`, `layout`, `photo_extension`, `video_extension`,
/// `existing_paths?`); выход: JSON `LayoutPlan`.
#[uniffi::export]
pub fn plan_layout(request_json: String) -> Result<String, FfiError> {
    let request: LayoutRequest = parse_json("plan_layout", &request_json)?;
    if request.photo_extension.trim().is_empty() || request.video_extension.trim().is_empty() {
        return Err(FfiError::invalid(
            "plan_layout: расширения фото/видео не должны быть пустыми",
        ));
    }
    let plan = pipeline_plan_layout(&request);
    to_json(&plan)
}
