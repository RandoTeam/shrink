//! Preflight: суммарный прогноз выбранных файлов и проверка свободного места.

use serde::{Deserialize, Serialize};
use shrink_core::{
    MediaItem, PhotoSettings, ValidationError, VideoSettings, validate_photo_settings,
    validate_video_settings,
};

use crate::calibration::Calibration;
use crate::formula::{
    SelectionEstimate, SizeEstimate, estimate_selection_photo_with_calibration,
    estimate_selection_video_with_calibration,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "settings", rename_all = "snake_case")]
pub enum EstimateTarget {
    Photo(PhotoSettings),
    Video(VideoSettings),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreflightStatus {
    Enough,
    Tight,
    NotEnough,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preflight {
    pub selected_count: usize,
    pub item_estimates: Vec<SizeEstimate>,
    pub total_low_bytes: u64,
    pub total_expected_bytes: u64,
    pub total_high_bytes: u64,
    pub reserve_bytes: u64,
    /// `total_high_bytes + reserve_bytes` — верхняя граница требуемого места.
    pub required_bytes: u64,
    pub free_bytes: u64,
    pub status: PreflightStatus,
    /// Можно ли запускать конвертацию (файлы выбраны и места достаточно).
    pub can_proceed: bool,
    pub message: String,
}

/// Проверяет настройки перед прогнозом/запуском.
pub fn validate_settings_for_estimate(target: &EstimateTarget) -> Result<(), ValidationError> {
    match target {
        EstimateTarget::Photo(s) => validate_photo_settings(s),
        EstimateTarget::Video(s) => validate_video_settings(s),
    }
}

/// Считает прогноз по выбранным файлам (только подходящего типа) и сравнивает
/// верхнюю границу + резерв со свободным местом.
pub fn preflight(
    items: &[MediaItem],
    target: &EstimateTarget,
    free_bytes: u64,
    reserve_bytes: u64,
) -> Result<Preflight, ValidationError> {
    preflight_with_calibration(
        items,
        target,
        free_bytes,
        reserve_bytes,
        &Calibration::default(),
    )
}

/// Preflight с переданной калибровкой (шаг G5.3): верхняя граница считается по
/// откалиброванным диапазонам, чтобы блокировка по месту была согласована с прогнозом.
pub fn preflight_with_calibration(
    items: &[MediaItem],
    target: &EstimateTarget,
    free_bytes: u64,
    reserve_bytes: u64,
    calibration: &Calibration,
) -> Result<Preflight, ValidationError> {
    validate_settings_for_estimate(target)?;
    let selection = match target {
        EstimateTarget::Photo(s) => {
            estimate_selection_photo_with_calibration(items, s, calibration)
        }
        EstimateTarget::Video(s) => {
            estimate_selection_video_with_calibration(items, s, calibration)
        }
    };
    Ok(build_preflight(selection, free_bytes, reserve_bytes))
}

fn build_preflight(selection: SelectionEstimate, free_bytes: u64, reserve_bytes: u64) -> Preflight {
    let selected_count = selection.items.len();
    let required_bytes = selection.total_high_bytes.saturating_add(reserve_bytes);
    let (status, message) = if required_bytes > free_bytes {
        (
            PreflightStatus::NotEnough,
            format!(
                "Недостаточно места: нужно до {} (с резервом {}), свободно {}",
                human_bytes(selection.total_high_bytes),
                human_bytes(reserve_bytes),
                human_bytes(free_bytes)
            ),
        )
    } else if u128::from(required_bytes) * 100 > u128::from(free_bytes) * 70 {
        (
            PreflightStatus::Tight,
            format!(
                "Места впритык: потребуется до {}, свободно {}",
                human_bytes(required_bytes),
                human_bytes(free_bytes)
            ),
        )
    } else {
        (
            PreflightStatus::Enough,
            format!(
                "Места достаточно: потребуется до {}, свободно {}",
                human_bytes(required_bytes),
                human_bytes(free_bytes)
            ),
        )
    };
    let can_proceed = selected_count > 0 && status != PreflightStatus::NotEnough;
    let message = if selected_count == 0 {
        "Нет выбранных файлов подходящего типа".to_owned()
    } else {
        message
    };
    Preflight {
        selected_count,
        item_estimates: selection.items,
        total_low_bytes: selection.total_low_bytes,
        total_expected_bytes: selection.total_expected_bytes,
        total_high_bytes: selection.total_high_bytes,
        reserve_bytes,
        required_bytes,
        free_bytes,
        status,
        can_proceed,
        message,
    }
}

/// Компактное человекочитаемое представление байт (для сообщений; UI форматирует сам).
#[must_use]
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КиБ", "МиБ", "ГиБ", "ТиБ"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::SelectionEstimate;
    use shrink_core::{MediaKind, PhotoCodec};

    fn item(id: &str, kind: MediaKind, size: u64, duration_ms: u64) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: String::new(),
            kind,
            display_name: format!("{id}.jpg"),
            folder: "Pictures/1".to_owned(),
            bucket: "1".to_owned(),
            capture_date_ms: 0,
            date_added_ms: 0,
            size_bytes: size,
            width: 4000,
            height: 3000,
            duration_ms,
            mime: String::new(),
            format: "jpg".to_owned(),
            root_folder: None,
            companion_uris: Vec::new(),
            features: Vec::new(),
        }
    }

    #[test]
    fn enough_tight_not_enough_thresholds() {
        let selection = SelectionEstimate {
            items: vec![SizeEstimate {
                media_id: "a".to_owned(),
                low_bytes: 80,
                expected_bytes: 100,
                high_bytes: 120,
                method: crate::EstimateMethod::PhotoModel,
            }],
            total_low_bytes: 80,
            total_expected_bytes: 100,
            total_high_bytes: 120,
        };
        let pf = build_preflight(selection.clone(), 10_000, 100);
        assert_eq!(pf.status, PreflightStatus::Enough);
        assert!(pf.can_proceed);
        assert_eq!(pf.required_bytes, 220);

        let pf = build_preflight(selection.clone(), 300, 100); // 220 <= 300, но > 70% (=210)
        assert_eq!(pf.status, PreflightStatus::Tight);
        assert!(pf.can_proceed);

        let pf = build_preflight(selection, 200, 100); // 220 > 200
        assert_eq!(pf.status, PreflightStatus::NotEnough);
        assert!(!pf.can_proceed);
        assert!(pf.message.contains("Недостаточно"));
    }

    #[test]
    fn empty_selection_cannot_proceed() {
        let items: Vec<MediaItem> = vec![item("v", MediaKind::Video, 1_000_000, 10_000)];
        let target = EstimateTarget::Photo(PhotoSettings {
            codec: PhotoCodec::Jxl,
            ..PhotoSettings::default()
        });
        let pf = preflight(&items, &target, 10_000_000, 1_000_000).unwrap();
        assert_eq!(pf.selected_count, 0);
        assert!(!pf.can_proceed);
        assert_eq!(pf.status, PreflightStatus::Enough);
        assert!(pf.message.contains("Нет выбранных"));
    }

    #[test]
    fn preflight_sums_selected_photos_and_checks_space() {
        let items = vec![
            item("a", MediaKind::Photo, 2_000_000, 0),
            item("b", MediaKind::Photo, 2_000_000, 0),
            item("v", MediaKind::Video, 100_000_000, 60_000),
        ];
        let target = EstimateTarget::Photo(PhotoSettings::default());
        let pf = preflight(&items, &target, 50_000_000, 1_000_000).unwrap();
        assert_eq!(pf.selected_count, 2);
        assert_eq!(pf.item_estimates.len(), 2);
        assert_eq!(
            pf.total_high_bytes,
            pf.item_estimates.iter().map(|e| e.high_bytes).sum::<u64>()
        );
        assert!(pf.can_proceed);
    }

    #[test]
    fn invalid_settings_are_rejected_before_estimating() {
        let target = EstimateTarget::Photo(PhotoSettings {
            quality: 0,
            ..PhotoSettings::default()
        });
        let err = preflight(&[], &target, 1000, 0).unwrap_err();
        assert_eq!(err.field, "quality");
    }

    #[test]
    fn human_bytes_formats_units() {
        assert_eq!(human_bytes(0), "0 Б");
        assert_eq!(human_bytes(1024), "1.0 КиБ");
        assert_eq!(human_bytes(1024 * 1024), "1.0 МиБ");
    }
}
