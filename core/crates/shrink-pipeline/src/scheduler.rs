//! Планирование очереди и политики запуска (зарядка/батарея/параллелизм).

use serde::{Deserialize, Serialize};

use crate::power::PowerMode;
use crate::{ItemState, JobManifest};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunPolicy {
    pub max_concurrency: usize,
    pub charging_only: bool,
    pub min_battery_percent: u8,
    /// Максимальная длительность одного запуска FGS до явной паузы (6 ч по Android).
    pub max_fgs_minutes: u32,
    /// Ступень мощности 1..5 (потоки для текущего файла).
    #[serde(default)]
    pub power_mode: PowerMode,
    /// Умный многопоточный фото-режим (несколько фото одновременно по расчёту flow).
    #[serde(default = "default_smart")]
    pub smart_photo_parallelism: bool,
}

fn default_smart() -> bool {
    true
}

impl Default for RunPolicy {
    fn default() -> Self {
        Self {
            max_concurrency: 1,
            charging_only: false,
            min_battery_percent: 15,
            max_fgs_minutes: 360,
            power_mode: PowerMode::Balanced,
            smart_photo_parallelism: true,
        }
    }
}

impl RunPolicy {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=8).contains(&self.max_concurrency) {
            return Err("max_concurrency должен быть 1..=8".to_owned());
        }
        if self.min_battery_percent > 100 {
            return Err("min_battery_percent должен быть 0..=100".to_owned());
        }
        if !(15..=360).contains(&self.max_fgs_minutes) {
            return Err("max_fgs_minutes должен быть 15..=360 (лимит FGS 6 ч)".to_owned());
        }
        Ok(())
    }

    /// Бюджет потоков для текущего устройства.
    #[must_use]
    pub fn effective_threads(&self, logical_cores: u32) -> u32 {
        self.power_mode.threads_for_cores(logical_cores)
    }

    /// Можно ли начинать/продолжать работу в текущем энергосостоянии.
    #[must_use]
    pub fn allows_run(&self, charging: bool, battery_percent: u8) -> bool {
        if self.charging_only && !charging {
            return false;
        }
        battery_percent >= self.min_battery_percent || charging
    }

    /// Сколько ещё элементов можно запустить параллельно.
    #[must_use]
    pub fn available_slots(&self, running: usize) -> usize {
        self.max_concurrency.saturating_sub(running)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scheduler {
    pub policy: RunPolicy,
}

impl Scheduler {
    #[must_use]
    pub fn new(policy: RunPolicy) -> Self {
        Self { policy }
    }

    /// Индексы `Pending`-элементов, которые можно взять в работу сейчас.
    #[must_use]
    pub fn next_batch(
        &self,
        manifest: &JobManifest,
        charging: bool,
        battery_percent: u8,
    ) -> Vec<usize> {
        if !self.policy.allows_run(charging, battery_percent) {
            return Vec::new();
        }
        let running = manifest
            .items
            .iter()
            .filter(|i| {
                matches!(
                    i.state,
                    ItemState::Analyzing
                        | ItemState::Converting
                        | ItemState::Verifying
                        | ItemState::Publishing
                )
            })
            .count();
        let slots = self.policy.available_slots(running);
        if slots == 0 {
            return Vec::new();
        }
        manifest
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.state == ItemState::Pending)
            .map(|(idx, _)| idx)
            .take(slots)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{JobItem, JobManifest};
    use shrink_core::{MediaItem, MediaKind};

    fn manifest(n: usize) -> JobManifest {
        let items = (0..n)
            .map(|i| {
                JobItem::new(
                    MediaItem {
                        id: format!("id{i}"),
                        uri: String::new(),
                        kind: MediaKind::Photo,
                        display_name: "x.jpg".to_owned(),
                        folder: "Pictures".to_owned(),
                        bucket: "Pictures".to_owned(),
                        capture_date_ms: 0,
                        date_added_ms: 0,
                        size_bytes: 1,
                        width: 1,
                        height: 1,
                        duration_ms: 0,
                        mime: String::new(),
                        format: "jpg".to_owned(),
                        root_folder: None,
                        companion_uris: Vec::new(),
                        features: Vec::new(),
                    },
                    format!("{i}.avif"),
                )
            })
            .collect();
        JobManifest::new("j", 0, items)
    }

    #[test]
    fn takes_only_free_slots() {
        let mut m = manifest(5);
        let s = Scheduler::new(RunPolicy {
            max_concurrency: 2,
            ..RunPolicy::default()
        });
        assert_eq!(s.next_batch(&m, false, 50), vec![0, 1]);
        m.begin_item(0, ItemState::Converting);
        m.begin_item(1, ItemState::Converting);
        assert!(s.next_batch(&m, false, 50).is_empty());
        m.fail_item(1, crate::JobErrorInfo::new("x", "y"));
        assert_eq!(s.next_batch(&m, false, 50), vec![2]);
    }

    #[test]
    fn charging_and_battery_policy() {
        let m = manifest(1);
        let s = Scheduler::new(RunPolicy {
            charging_only: true,
            min_battery_percent: 20,
            ..RunPolicy::default()
        });
        assert!(s.next_batch(&m, false, 90).is_empty());
        assert_eq!(s.next_batch(&m, true, 5), vec![0]);

        let s = Scheduler::new(RunPolicy::default());
        assert!(s.next_batch(&m, false, 10).is_empty());
        assert_eq!(s.next_batch(&m, false, 20), vec![0]);
    }

    #[test]
    fn policy_validation() {
        let p = RunPolicy {
            max_concurrency: 0,
            ..RunPolicy::default()
        };
        assert!(p.validate().is_err());
        let p = RunPolicy {
            max_fgs_minutes: 361,
            ..RunPolicy::default()
        };
        assert!(p.validate().is_err());
        assert!(RunPolicy::default().validate().is_ok());
    }
}
