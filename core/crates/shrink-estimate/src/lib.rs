//! `shrink-estimate` — прогноз размера результата и preflight свободного места.
//!
//! Для target-bitrate считается точная формула (видео + аудио + оверхед контейнера).
//! Для CRF и фото — эвристика, калибруемая по реальным микропрогонам (шаг 18);
//! наружу всегда отдаётся диапазон `[low, expected, high]`, а не ложная точность.

pub mod calibrate;
pub mod calibration;
pub mod formula;
pub mod preflight;
pub mod sample;

pub use calibrate::{
    CalibrationMetrics, CalibrationReport, CalibrationSample, calibrate_corpus, write_report,
};
pub use calibration::{Calibration, CalibrationError, CalibrationStore};
pub use formula::{
    EstimateMethod, SelectionEstimate, SizeEstimate, estimate_photo,
    estimate_photo_with_calibration, estimate_selection_photo,
    estimate_selection_photo_with_calibration, estimate_selection_video,
    estimate_selection_video_with_calibration, estimate_video, estimate_video_with_calibration,
};
pub use preflight::{
    EstimateTarget, Preflight, PreflightStatus, preflight, preflight_with_calibration,
    validate_settings_for_estimate,
};
