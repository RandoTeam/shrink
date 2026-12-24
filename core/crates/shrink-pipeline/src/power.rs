//! Пять ступеней мощности устройства и градация потоков по числу ядер.

use serde::{Deserialize, Serialize};

/// 1 — Экономный, 2 — Лёгкий, 3 — Сбалансированный, 4 — Быстрый, 5 — Максимум.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    Economy,
    Light,
    #[default]
    Balanced,
    Fast,
    Maximum,
}

impl PowerMode {
    pub const ALL: [Self; 5] = [
        Self::Economy,
        Self::Light,
        Self::Balanced,
        Self::Fast,
        Self::Maximum,
    ];

    #[must_use]
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Economy),
            2 => Some(Self::Light),
            3 => Some(Self::Balanced),
            4 => Some(Self::Fast),
            5 => Some(Self::Maximum),
            _ => None,
        }
    }

    #[must_use]
    pub fn number(self) -> u8 {
        match self {
            Self::Economy => 1,
            Self::Light => 2,
            Self::Balanced => 3,
            Self::Fast => 4,
            Self::Maximum => 5,
        }
    }

    #[must_use]
    pub fn title_ru(self) -> &'static str {
        match self {
            Self::Economy => "Экономный",
            Self::Light => "Лёгкий",
            Self::Balanced => "Сбалансированный",
            Self::Fast => "Быстрый",
            Self::Maximum => "Максимум",
        }
    }

    /// Число потоков для уровня мощности при `cores` логических ядрах.
    /// L1=1; L2=max(2, round(N/4)); L3=max(L2+1, round(N/2));
    /// L4=max(L3+1, round(3N/4)); L5=N; всё в пределах 1..=N.
    #[must_use]
    pub fn threads_for_cores(self, cores: u32) -> u32 {
        let n = cores.max(1);
        match self {
            Self::Economy => 1,
            Self::Light => ((f64::from(n) * 0.25).round() as u32).max(2).clamp(1, n),
            Self::Balanced => {
                let l2 = Self::Light.threads_for_cores(n);
                let round_half = (f64::from(n) * 0.5).round() as u32;
                round_half.max(l2 + 1).clamp(1, n)
            }
            Self::Fast => {
                let l3 = Self::Balanced.threads_for_cores(n);
                let round_3q = (f64::from(n) * 0.75).round() as u32;
                round_3q.max(l3 + 1).clamp(1, n)
            }
            Self::Maximum => n,
        }
    }
}

/// Полная таблица потоков для всех 5 ступеней при `cores` ядрах.
#[must_use]
pub fn threads_table(cores: u32) -> [u32; 5] {
    PowerMode::ALL.map(|m| m.threads_for_cores(cores))
}

#[must_use]
pub fn threads_for_cores(mode: PowerMode, cores: u32) -> u32 {
    mode.threads_for_cores(cores)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_for_common_core_counts() {
        assert_eq!(threads_table(8), [1, 2, 4, 6, 8]);
        assert_eq!(threads_table(12), [1, 3, 6, 9, 12]);
        assert_eq!(threads_table(6), [1, 2, 3, 5, 6]);
        assert_eq!(threads_table(16), [1, 4, 8, 12, 16]);
        assert_eq!(threads_table(5), [1, 2, 3, 4, 5]);
        assert_eq!(threads_table(4), [1, 2, 3, 4, 4]);
    }

    #[test]
    fn invariants_for_many_core_counts() {
        for n in 1..=64 {
            let t = threads_table(n);
            assert_eq!(t[0], 1, "economy must be 1 for N={n}");
            assert_eq!(t[4], n, "maximum must equal all cores for N={n}");
            for i in 1..5 {
                assert!(t[i] >= t[i - 1], "non-decreasing at {i} for N={n}");
                assert!(t[i] <= n, "not above N at {i} for N={n}");
            }
        }
    }

    #[test]
    fn invalid_mode_numbers_are_rejected_and_roundtrip() {
        assert!(PowerMode::from_u8(0).is_none());
        assert!(PowerMode::from_u8(6).is_none());
        for m in PowerMode::ALL {
            assert_eq!(PowerMode::from_u8(m.number()), Some(m));
            assert!(!m.title_ru().is_empty());
        }
        assert_eq!(PowerMode::default(), PowerMode::Balanced);
        let json = serde_json::to_string(&PowerMode::Fast).unwrap();
        assert_eq!(json, "\"fast\"");
    }

    #[test]
    fn zero_cores_is_clamped_to_one() {
        assert_eq!(threads_table(0), [1, 1, 1, 1, 1]);
    }
    #[test]
    fn power_mode_thread_budget_contract() {
        assert_eq!(PowerMode::from_u8(1), Some(PowerMode::Economy));
        assert_eq!(PowerMode::from_u8(3), Some(PowerMode::Balanced));
        assert_eq!(PowerMode::from_u8(5), Some(PowerMode::Maximum));
        assert!(PowerMode::from_u8(0).is_none());
        assert_eq!(PowerMode::default().number(), 3);
        assert_eq!(threads_table(12), [1, 3, 6, 9, 12]);
        assert_eq!(PowerMode::Light.threads_for_cores(12), 3);
        assert_eq!(PowerMode::Balanced.threads_for_cores(12), 6);
        assert_eq!(threads_for_cores(PowerMode::Fast, 12), 9);
    }
}
