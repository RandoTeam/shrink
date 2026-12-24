//! Температурная политика: пороги остановки/возобновления и автогистерезис.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MIN_TEMPERATURE_C: u8 = 30;
pub const MAX_TEMPERATURE_C: u8 = 50;
pub const DEFAULT_STOP_C: u8 = 45;
pub const DEFAULT_RESUME_C: u8 = 42;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ThermalError {
    #[error(
        "порог {field} должен быть в диапазоне {MIN_TEMPERATURE_C}..={MAX_TEMPERATURE_C} °C, получено {value}"
    )]
    OutOfRange { field: &'static str, value: u8 },
    #[error("порог возобновления ({resume} °C) должен быть ниже порога остановки ({stop} °C)")]
    ResumeNotBelowStop { stop: u8, resume: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThermalPolicy {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_stop")]
    pub stop_celsius: u8,
    /// Тумблер ручного порога возобновления (по умолчанию выключен — работает автогистерезис).
    #[serde(default)]
    pub resume_override_enabled: bool,
    /// Значение второго ползунка (используется только при `resume_override_enabled`).
    #[serde(default = "default_resume")]
    pub resume_celsius: u8,
}

fn default_stop() -> u8 {
    DEFAULT_STOP_C
}

fn default_resume() -> u8 {
    DEFAULT_RESUME_C
}

impl Default for ThermalPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            stop_celsius: DEFAULT_STOP_C,
            resume_override_enabled: false,
            resume_celsius: DEFAULT_RESUME_C,
        }
    }
}

/// Автогистерезис: на сколько градусов должна остыть батарея от порога остановки.
/// 30–36 → 1 °C; 37–41 → 2 °C; 42–46 → 3 °C; 47–50 → 5 °C.
#[must_use]
pub fn auto_hysteresis(stop_celsius: u8) -> u8 {
    match stop_celsius {
        30..=36 => 1,
        37..=41 => 2,
        42..=46 => 3,
        // 47..=50, а также вне диапазона (валидация не пропустит) — консервативно 5.
        _ => 5,
    }
}

impl ThermalPolicy {
    pub fn validate(&self) -> Result<(), ThermalError> {
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&self.stop_celsius) {
            return Err(ThermalError::OutOfRange {
                field: "stop_celsius",
                value: self.stop_celsius,
            });
        }
        if !(MIN_TEMPERATURE_C..=MAX_TEMPERATURE_C).contains(&self.resume_celsius) {
            return Err(ThermalError::OutOfRange {
                field: "resume_celsius",
                value: self.resume_celsius,
            });
        }
        if self.resume_override_enabled && self.resume_celsius >= self.stop_celsius {
            return Err(ThermalError::ResumeNotBelowStop {
                stop: self.stop_celsius,
                resume: self.resume_celsius,
            });
        }
        Ok(())
    }

    /// Эффективный порог возобновления (может быть 29 °C для stop=30 в авто-режиме).
    pub fn effective_resume_celsius(&self) -> Result<u8, ThermalError> {
        self.validate()?;
        if self.resume_override_enabled {
            Ok(self.resume_celsius)
        } else {
            Ok(self
                .stop_celsius
                .saturating_sub(auto_hysteresis(self.stop_celsius)))
        }
    }

    /// Решение по текущей температуре (в десятых долях °C: 445 = 44.5 °C).
    /// `currently_thermal_paused` — находимся ли мы уже в температурной паузе.
    #[must_use]
    pub fn decide(&self, currently_thermal_paused: bool, temp_tenths: i32) -> ThermalDecision {
        if !self.enabled {
            return ThermalDecision::Stay;
        }
        let Ok(resume_c) = self.effective_resume_celsius() else {
            return ThermalDecision::Stay;
        };
        let stop_tenths = i32::from(self.stop_celsius) * 10;
        let resume_tenths = i32::from(resume_c) * 10;
        if !currently_thermal_paused && temp_tenths >= stop_tenths {
            ThermalDecision::Pause
        } else if currently_thermal_paused && temp_tenths <= resume_tenths {
            ThermalDecision::Resume
        } else {
            ThermalDecision::Stay
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalDecision {
    Stay,
    Pause,
    Resume,
}

/// Температура в человекочитаемый вид (для UI/логов).
#[must_use]
pub fn format_temperature(temp_tenths: i32) -> String {
    format!("{:.1} °C", f64::from(temp_tenths) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_policy_is_off_auto_with_disabled_manual_slider() {
        let p = ThermalPolicy::default();
        assert!(!p.enabled);
        assert!(!p.resume_override_enabled);
        assert_eq!(p.stop_celsius, 45);
        assert_eq!(p.resume_celsius, 42);
        p.validate().unwrap();
        assert_eq!(p.effective_resume_celsius().unwrap(), 42);
        assert_eq!(p.decide(false, 600), ThermalDecision::Stay);
    }

    #[test]
    #[allow(clippy::match_same_arms)]
    fn auto_hysteresis_table_for_all_stop_values() {
        let expected = |stop: u8| -> u8 {
            match stop {
                30 => 29,
                31 => 30,
                32 => 31,
                33 => 32,
                34 => 33,
                35 => 34,
                36 => 35,
                37 => 35,
                38 => 36,
                39 => 37,
                40 => 38,
                41 => 39,
                42 => 39,
                43 => 40,
                44 => 41,
                45 => 42,
                46 => 43,
                47 => 42,
                48 => 43,
                49 => 44,
                50 => 45,
                _ => unreachable!(),
            }
        };
        for stop in 30..=50 {
            let p = ThermalPolicy {
                enabled: true,
                stop_celsius: stop,
                resume_override_enabled: false,
                resume_celsius: 30,
            };
            assert_eq!(
                p.effective_resume_celsius().unwrap(),
                expected(stop),
                "stop={stop}"
            );
        }
    }

    #[test]
    fn auto_mode_covers_all_ranges() {
        assert_eq!(auto_hysteresis(30), 1);
        assert_eq!(auto_hysteresis(36), 1);
        assert_eq!(auto_hysteresis(37), 2);
        assert_eq!(auto_hysteresis(41), 2);
        assert_eq!(auto_hysteresis(42), 3);
        assert_eq!(auto_hysteresis(46), 3);
        assert_eq!(auto_hysteresis(47), 5);
        assert_eq!(auto_hysteresis(50), 5);
    }

    #[test]
    fn manual_resume_validation_and_override() {
        let valid = ThermalPolicy {
            enabled: true,
            stop_celsius: 45,
            resume_override_enabled: true,
            resume_celsius: 41,
        };
        valid.validate().unwrap();
        assert_eq!(valid.effective_resume_celsius().unwrap(), 41);

        for bad in [45, 46, 50] {
            let p = ThermalPolicy {
                enabled: true,
                stop_celsius: 45,
                resume_override_enabled: true,
                resume_celsius: bad,
            };
            assert!(matches!(
                p.validate(),
                Err(ThermalError::ResumeNotBelowStop { .. })
            ));
        }
        let out = ThermalPolicy {
            stop_celsius: 29,
            ..ThermalPolicy::default()
        };
        assert!(matches!(
            out.validate(),
            Err(ThermalError::OutOfRange { .. })
        ));
        let out = ThermalPolicy {
            stop_celsius: 51,
            ..ThermalPolicy::default()
        };
        assert!(matches!(
            out.validate(),
            Err(ThermalError::OutOfRange { .. })
        ));
        let out = ThermalPolicy {
            resume_override_enabled: true,
            resume_celsius: 51,
            stop_celsius: 50,
            ..ThermalPolicy::default()
        };
        assert!(out.validate().is_err());
    }

    #[test]
    fn decision_boundaries_and_hysteresis() {
        let p = ThermalPolicy {
            enabled: true,
            stop_celsius: 45,
            resume_override_enabled: false,
            resume_celsius: 42,
        };
        // 44.9 — ещё не остановка; 45.0 — остановка.
        assert_eq!(p.decide(false, 449), ThermalDecision::Stay);
        assert_eq!(p.decide(false, 450), ThermalDecision::Pause);
        // В паузе 43.0 — ещё рано (эффективный resume 42.0); 42.0 — возобновляем.
        assert_eq!(p.decide(true, 430), ThermalDecision::Stay);
        assert_eq!(p.decide(true, 420), ThermalDecision::Resume);
        assert_eq!(p.decide(true, 415), ThermalDecision::Resume);
        // Выше stop в паузе — остаёмся в паузе.
        assert_eq!(p.decide(true, 470), ThermalDecision::Stay);
    }

    #[test]
    fn disabled_policy_never_pauses_or_resumes() {
        let p = ThermalPolicy {
            enabled: false,
            stop_celsius: 30,
            ..ThermalPolicy::default()
        };
        assert_eq!(p.decide(false, 900), ThermalDecision::Stay);
        assert_eq!(p.decide(true, 100), ThermalDecision::Stay);
    }

    #[test]
    fn format_temperature_one_decimal() {
        assert_eq!(format_temperature(445), "44.5 °C");
        assert_eq!(format_temperature(420), "42.0 °C");
    }
}
