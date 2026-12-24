//! Калибровка эвристик по реальным микропрогонам.
//!
//! На шаге 8 хранилище и формат фиксируются; шаг 18 наполняет его результатами
//! измерений на корпусе и использует поправочные коэффициенты в прогнозе.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CALIBRATION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum CalibrationError {
    #[error("не удалось прочитать калибровку: {0}")]
    Io(#[from] std::io::Error),
    #[error("некорректная калибровка: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("неподдерживаемая версия схемы калибровки: {0}")]
    Schema(u32),
    #[error("некорректное значение калибровки: {0}")]
    Invalid(String),
    #[error("ошибка прогона калибровки: {0}")]
    Process(String),
}

/// Поправочные коэффициенты. `1.0` — без поправки.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calibration {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    /// Базовый множитель CRF-эвристики (доля от размера исходника при CRF 28).
    #[serde(default = "default_crf_base")]
    pub crf_base_ratio: f64,
    /// Множитель прогноза фото (общий для всех кодеков).
    #[serde(default = "one")]
    pub photo_multiplier: f64,
    /// Поправки по кодекам: `jxl`, `avif`, `webp`, ... (множители к базовой формуле).
    #[serde(default)]
    pub photo_codec_multipliers: BTreeMap<String, f64>,
    /// Нижняя и верхняя границы наблюдаемого отношения факт/база по кодекам —
    /// для честного диапазона `[low, high]` при большом разбросе сжимаемости исходников.
    #[serde(default)]
    pub photo_codec_low_multipliers: BTreeMap<String, f64>,
    #[serde(default)]
    pub photo_codec_high_multipliers: BTreeMap<String, f64>,
    /// Поправки по диапазонам CRF (ключ — `crf:0..63`), если появились в измерениях.
    #[serde(default)]
    pub video_corrections: BTreeMap<String, f64>,
    /// Число измеренных образцов (для отчёта/UI о достоверности).
    #[serde(default)]
    pub samples: u32,
}

fn default_schema() -> u32 {
    CALIBRATION_SCHEMA_VERSION
}

fn default_crf_base() -> f64 {
    0.55
}

fn one() -> f64 {
    1.0
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            schema_version: CALIBRATION_SCHEMA_VERSION,
            crf_base_ratio: default_crf_base(),
            photo_multiplier: 1.0,
            photo_codec_multipliers: BTreeMap::new(),
            photo_codec_low_multipliers: BTreeMap::new(),
            photo_codec_high_multipliers: BTreeMap::new(),
            video_corrections: BTreeMap::new(),
            samples: 0,
        }
    }
}

impl Calibration {
    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.schema_version != CALIBRATION_SCHEMA_VERSION {
            return Err(CalibrationError::Schema(self.schema_version));
        }
        if !self.crf_base_ratio.is_finite()
            || !self.photo_multiplier.is_finite()
            || self.crf_base_ratio <= 0.0
            || self.photo_multiplier <= 0.0
        {
            return Err(CalibrationError::Invalid(
                "коэффициент должен быть конечным и > 0".to_owned(),
            ));
        }
        if self
            .photo_codec_multipliers
            .values()
            .chain(self.photo_codec_low_multipliers.values())
            .chain(self.photo_codec_high_multipliers.values())
            .any(|v| !v.is_finite() || *v <= 0.0)
        {
            return Err(CalibrationError::Invalid(
                "множитель кодека должен быть конечным и > 0".to_owned(),
            ));
        }
        for (codec, low) in &self.photo_codec_low_multipliers {
            if let Some(high) = self.photo_codec_high_multipliers.get(codec) {
                if low > high {
                    return Err(CalibrationError::Invalid(format!(
                        "границы кодека {codec}: low {low} > high {high}"
                    )));
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn photo_codec_multiplier(&self, codec: &str) -> f64 {
        self.photo_codec_multipliers
            .get(codec)
            .copied()
            .unwrap_or(1.0)
            .max(0.05)
    }

    /// Наблюдаемый диапазон отношения факт/база для кодека `low..high`, если откалиброван.
    #[must_use]
    pub fn photo_codec_range(&self, codec: &str) -> Option<(f64, f64)> {
        let low = *self.photo_codec_low_multipliers.get(codec)?;
        let high = *self.photo_codec_high_multipliers.get(codec)?;
        (low.is_finite() && high.is_finite() && low > 0.0 && high >= low).then_some((low, high))
    }
}

#[derive(Debug, Clone, Default)]
pub struct CalibrationStore {
    path: Option<std::path::PathBuf>,
    calibration: Calibration,
}

impl CalibrationStore {
    #[must_use]
    pub fn in_memory() -> Self {
        Self {
            path: None,
            calibration: Calibration::default(),
        }
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, CalibrationError> {
        let path = path.as_ref().to_path_buf();
        if !path.exists() {
            return Ok(Self {
                path: Some(path),
                calibration: Calibration::default(),
            });
        }
        let text = std::fs::read_to_string(&path)?;
        let calibration: Calibration = serde_json::from_str(&text)?;
        calibration.validate()?;
        Ok(Self {
            path: Some(path),
            calibration,
        })
    }

    pub fn save(&self) -> Result<(), CalibrationError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.calibration)?;
        std::fs::write(path, text)?;
        Ok(())
    }

    #[must_use]
    pub fn calibration(&self) -> &Calibration {
        &self.calibration
    }

    pub fn set_calibration(&mut self, calibration: Calibration) {
        self.calibration = calibration;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        let c = Calibration::default();
        c.validate().unwrap();
        assert_eq!(c.photo_codec_multiplier("jxl"), 1.0);
        assert_eq!(c.photo_codec_multiplier("avif"), 1.0);
    }

    #[test]
    fn store_roundtrip_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("calibration.json");
        let mut store = CalibrationStore::open(&path).unwrap();
        let custom = Calibration {
            photo_multiplier: 1.15,
            samples: 12,
            ..Calibration::default()
        };
        store.set_calibration(custom.clone());
        store.save().unwrap();
        let loaded = CalibrationStore::open(&path).unwrap();
        assert_eq!(loaded.calibration(), &custom);
    }

    #[test]
    fn rejects_wrong_schema() {
        let c = Calibration {
            schema_version: 99,
            ..Calibration::default()
        };
        assert!(matches!(c.validate(), Err(CalibrationError::Schema(99))));
    }

    #[test]
    fn rejects_negative_coefficients() {
        let c = Calibration {
            crf_base_ratio: -1.0,
            ..Calibration::default()
        };
        assert!(c.validate().is_err());
    }
}
