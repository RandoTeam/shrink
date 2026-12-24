//! Умный поток фото-воркеров: расчёт `workers` по CPU/RAM/температуре/SoC/очереди.

use shrink_pipeline::{PhotoFlowInput, compute_photo_flow as pipeline_compute_photo_flow};

use crate::api::{FfiError, parse_json, to_json};

/// Считает решение о параллелизме фото (`PhotoFlowDecision`).
///
/// Вход: JSON `PhotoFlowInput`; выход: JSON `PhotoFlowDecision`
/// (`workers`, `threads_per_worker`, лимиты, `limiting_factor`, `reason`, снимок входов).
#[uniffi::export]
pub fn compute_photo_flow(input_json: String) -> Result<String, FfiError> {
    let input: PhotoFlowInput = parse_json("compute_photo_flow", &input_json)?;
    if input.logical_cores == 0 {
        return Err(FfiError::invalid(
            "compute_photo_flow: logical_cores должен быть >= 1",
        ));
    }
    input
        .thermal_policy
        .validate()
        .map_err(|error| FfiError::invalid(error.to_string()))?;
    let decision = pipeline_compute_photo_flow(&input);
    to_json(&decision)
}

/// Алиас `compute_photo_flow` для Kotlin-моста (шаг 25.1): экспорт `photo_flow`
/// (`photoFlow` в биндингах) без конфликта имён с удаляемым Kotlin-дублём.
#[uniffi::export]
pub fn photo_flow(input_json: String) -> Result<String, FfiError> {
    compute_photo_flow(input_json)
}
