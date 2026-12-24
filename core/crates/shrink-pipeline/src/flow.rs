//! Умный поток фото-конвертации: математический расчёт числа одновременных
//! фото-воркеров по CPU/мощности, доступной RAM, температуре, SoC и очереди.

use serde::{Deserialize, Serialize};

use crate::power::PowerMode;
use crate::soc::SocProfile;
use crate::thermal::ThermalPolicy;

pub const RAM_BUDGET_PERCENT: u64 = 60;
pub const RAM_RESERVE_BYTES: u64 = 128 * 1024 * 1024;
pub const MIN_WORKER_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowLimit {
    SmartOff,
    ThermalPause,
    EmptyQueue,
    Cpu,
    Ram,
    Temperature,
    Soc,
    Queue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhotoWorkerCost {
    /// Оценка байт на пиксель при декодировании + кодировании (кодек-зависимо).
    pub bytes_per_pixel: f64,
    /// Фиксированная память на воркер (буферы, процесс).
    pub fixed_bytes: u64,
    /// Пиксели худшего (самого большого) фото в очереди.
    pub pixels: u64,
}

impl Default for PhotoWorkerCost {
    fn default() -> Self {
        Self {
            bytes_per_pixel: 8.0,
            fixed_bytes: 64 * 1024 * 1024,
            pixels: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoFlowInput {
    #[serde(default = "default_true")]
    pub smart_enabled: bool,
    #[serde(default)]
    pub power_mode: PowerMode,
    #[serde(default = "default_one")]
    pub logical_cores: u32,
    #[serde(default)]
    pub available_ram_bytes: Option<u64>,
    #[serde(default)]
    pub current_temp_tenths: Option<i32>,
    #[serde(default)]
    pub thermal_policy: ThermalPolicy,
    #[serde(default)]
    pub thermal_paused: bool,
    #[serde(default)]
    pub soc_profile: SocProfile,
    #[serde(default)]
    pub queued_photos: usize,
    #[serde(default)]
    pub worker_cost: PhotoWorkerCost,
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

impl Default for PhotoFlowInput {
    fn default() -> Self {
        Self {
            smart_enabled: true,
            power_mode: PowerMode::Balanced,
            logical_cores: 8,
            available_ram_bytes: Some(4 * 1024 * 1024 * 1024),
            current_temp_tenths: None,
            thermal_policy: ThermalPolicy::default(),
            thermal_paused: false,
            soc_profile: SocProfile::Generic,
            queued_photos: 1,
            worker_cost: PhotoWorkerCost::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhotoFlowDecision {
    pub smart_enabled: bool,
    pub workers: u32,
    pub threads_per_worker: u32,
    pub cpu_limit: u32,
    pub ram_limit: u32,
    pub temp_limit: u32,
    pub soc_limit: u32,
    pub queue_limit: u32,
    pub limiting_factor: FlowLimit,
    pub ram_insufficient: bool,
    pub temp_unavailable: bool,
    pub thermal_paused: bool,
    pub queued_photos: usize,
    pub inputs_snapshot: PhotoFlowInput,
    pub reason: String,
}

fn ram_limit_for(input: &PhotoFlowInput, cores: u32) -> (u32, bool) {
    let Some(avail) = input.available_ram_bytes else {
        return (1, false);
    };
    if input.worker_cost.pixels == 0 {
        return (1, true);
    }
    let usable = avail.saturating_mul(RAM_BUDGET_PERCENT) / 100;
    let usable = usable.saturating_sub(RAM_RESERVE_BYTES);
    let bpp = if input.worker_cost.bytes_per_pixel.is_finite()
        && input.worker_cost.bytes_per_pixel > 0.0
    {
        input.worker_cost.bytes_per_pixel
    } else {
        10.0
    };
    let pixel_bytes = (bpp * input.worker_cost.pixels as f64).ceil();
    let pixel_bytes = if pixel_bytes.is_finite() && pixel_bytes >= 0.0 {
        pixel_bytes as u64
    } else {
        u64::MAX
    };
    let per_worker = pixel_bytes
        .saturating_add(input.worker_cost.fixed_bytes)
        .max(MIN_WORKER_BYTES);
    let raw = usable / per_worker;
    let limited = raw.min(u64::from(cores)) as u32;
    (limited.max(1), usable < per_worker)
}

fn temp_limit_for(input: &PhotoFlowInput, cpu_limit: u32) -> u32 {
    let Some(temp) = input.current_temp_tenths else {
        return cpu_limit;
    };
    let stop_tenths = i32::from(input.thermal_policy.stop_celsius) * 10;
    let resume_c = input
        .thermal_policy
        .effective_resume_celsius()
        .unwrap_or_else(|_| input.thermal_policy.stop_celsius.saturating_sub(1));
    let resume_tenths = i32::from(resume_c) * 10;
    let span = stop_tenths - resume_tenths;
    let headroom = if span <= 0 {
        if temp < stop_tenths { 1.0 } else { 0.0 }
    } else {
        (f64::from(stop_tenths - temp) / f64::from(span)).clamp(0.0, 1.0)
    };
    let factor = 0.25 + 0.75 * headroom;
    let raw = (f64::from(cpu_limit) * factor).floor() as u32;
    raw.max(1)
}

/// Основной расчёт. Чистая функция: одинаковый вход → одинаковое решение.
#[must_use]
pub fn compute_photo_flow(input: &PhotoFlowInput) -> PhotoFlowDecision {
    let cores = input.logical_cores.max(1);
    let threads_budget = input.power_mode.threads_for_cores(cores);
    let cpu_limit = threads_budget;
    let (ram_limit, ram_insufficient) = ram_limit_for(input, cores);
    let temp_limit = temp_limit_for(input, cpu_limit);
    let soc_limit = input.soc_profile.max_photo_workers(cores);
    let queue_limit = u32::try_from(input.queued_photos).unwrap_or(u32::MAX);

    let temp_paused = input.thermal_paused
        || (input.thermal_policy.enabled
            && input
                .current_temp_tenths
                .is_some_and(|t| t >= i32::from(input.thermal_policy.stop_celsius) * 10));

    let (workers, limiting_factor) = if temp_paused {
        (0, FlowLimit::ThermalPause)
    } else if input.queued_photos == 0 {
        (0, FlowLimit::EmptyQueue)
    } else if !input.smart_enabled {
        (1, FlowLimit::SmartOff)
    } else {
        let limits = [
            (cpu_limit, FlowLimit::Cpu),
            (ram_limit, FlowLimit::Ram),
            (temp_limit, FlowLimit::Temperature),
            (soc_limit, FlowLimit::Soc),
            (queue_limit, FlowLimit::Queue),
        ];
        let (min_val, min_factor) = limits
            .iter()
            .copied()
            .min_by_key(|(value, _)| *value)
            .unwrap_or((1, FlowLimit::Cpu));
        (min_val.clamp(1, cores), min_factor)
    };

    let threads_per_worker = if workers <= 1 {
        threads_budget
    } else {
        (threads_budget / workers).max(1)
    };

    let reason = match limiting_factor {
        FlowLimit::SmartOff => "Умный многопоточный режим выключен — 1 фото за раз".to_owned(),
        FlowLimit::ThermalPause => {
            "Температурная пауза: новые фото-воркеры не запускаются".to_owned()
        }
        FlowLimit::EmptyQueue => "Нет фото в очереди".to_owned(),
        FlowLimit::Cpu => format!("Ограничение CPU: {cpu_limit} поток(ов) по PowerMode"),
        FlowLimit::Ram => format!("Ограничение RAM: доступно памяти на {ram_limit} воркер(ов)"),
        FlowLimit::Temperature => {
            format!("Ограничение температуры: безопасно до {temp_limit} воркер(ов)")
        }
        FlowLimit::Soc => format!("Ограничение SoC-профиля: до {soc_limit} фото-воркеров"),
        FlowLimit::Queue => format!("В очереди только {queue_limit} фото"),
    };

    PhotoFlowDecision {
        smart_enabled: input.smart_enabled,
        workers,
        threads_per_worker,
        cpu_limit,
        ram_limit,
        temp_limit,
        soc_limit,
        queue_limit,
        limiting_factor,
        ram_insufficient,
        temp_unavailable: input.current_temp_tenths.is_none(),
        thermal_paused: temp_paused,
        queued_photos: input.queued_photos,
        inputs_snapshot: input.clone(),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thermal::ThermalPolicy;
    use proptest::prelude::*;

    fn base_input() -> PhotoFlowInput {
        PhotoFlowInput {
            smart_enabled: true,
            power_mode: PowerMode::Balanced, // 4 потока на 8 ядрах
            logical_cores: 8,
            available_ram_bytes: Some(8 * 1024 * 1024 * 1024),
            current_temp_tenths: Some(350), // 35 °C, ниже resume 42
            thermal_policy: ThermalPolicy {
                enabled: true,
                stop_celsius: 45,
                resume_override_enabled: false,
                resume_celsius: 42,
            },
            thermal_paused: false,
            soc_profile: SocProfile::Generic,
            queued_photos: 6,
            worker_cost: PhotoWorkerCost {
                bytes_per_pixel: 8.0,
                fixed_bytes: 64 * 1024 * 1024,
                pixels: 12_000_000,
            },
        }
    }

    #[test]
    fn balanced_mode_temp35_generic_gives_four_workers() {
        let d = compute_photo_flow(&base_input());
        assert!(d.smart_enabled);
        assert_eq!(d.cpu_limit, 4);
        assert!(d.ram_limit >= 4);
        assert_eq!(d.soc_limit, 4);
        assert_eq!(d.temp_limit, 4);
        assert_eq!(d.queue_limit, 6);
        assert_eq!(d.workers, 4);
        assert_eq!(d.threads_per_worker, 1);
        assert_eq!(d.threads_per_worker * d.workers, 4);
        assert_ne!(d.limiting_factor, FlowLimit::SmartOff);
        assert_ne!(d.limiting_factor, FlowLimit::ThermalPause);
        assert!(!d.ram_insufficient);
        assert!(!d.temp_unavailable);
        assert!(!d.thermal_paused);
    }

    #[test]
    fn smart_off_forces_one_worker_and_full_threads() {
        let mut input = base_input();
        input.smart_enabled = false;
        let d = compute_photo_flow(&input);
        assert_eq!(d.workers, 1);
        assert_eq!(d.threads_per_worker, 4);
        assert_eq!(d.limiting_factor, FlowLimit::SmartOff);
        assert!(d.reason.contains("выключен"));
    }

    #[test]
    fn thermal_pause_blocks_new_workers_even_when_smart_off() {
        let mut input = base_input();
        input.thermal_paused = true;
        input.smart_enabled = false;
        let d = compute_photo_flow(&input);
        assert_eq!(d.workers, 0);
        assert_eq!(d.limiting_factor, FlowLimit::ThermalPause);
        // Без флага паузы, но при enabled и temp >= stop — тоже 0.
        let mut hot = base_input();
        hot.current_temp_tenths = Some(450);
        let d = compute_photo_flow(&hot);
        assert_eq!(d.workers, 0);
        assert!(d.thermal_paused);
        // Та же температура при выключенной термопаузе не блокирует, но снижает лимит до 1.
        hot.thermal_policy.enabled = false;
        let d = compute_photo_flow(&hot);
        assert_eq!(d.workers, 1);
        assert_eq!(d.temp_limit, 1);
        assert_eq!(d.limiting_factor, FlowLimit::Temperature);
    }

    #[test]
    fn temperature_headroom_reduces_workers_smoothly() {
        // PowerMode 3 = 4 потока; stop 45 / resume 42 (span 30 tenths).
        let mut input = base_input();
        input.current_temp_tenths = Some(440); // headroom = (450-440)/30 = 1/3
        let d = compute_photo_flow(&input);
        assert_eq!(d.cpu_limit, 4);
        assert_eq!(d.temp_limit, 2); // floor(4 * (0.25+0.75/3)) = floor(2) = 2
        assert_eq!(d.workers, 2);
        assert_eq!(d.threads_per_worker, 2);

        input.current_temp_tenths = Some(449);
        assert_eq!(compute_photo_flow(&input).temp_limit, 1);
        input.current_temp_tenths = Some(420);
        assert_eq!(compute_photo_flow(&input).temp_limit, 4);
        input.current_temp_tenths = Some(360);
        assert_eq!(compute_photo_flow(&input).temp_limit, 4);
    }

    #[test]
    fn missing_temperature_uses_no_thermal_limit_and_flags_it() {
        let mut input = base_input();
        input.current_temp_tenths = None;
        let d = compute_photo_flow(&input);
        assert!(d.temp_unavailable);
        assert_eq!(d.temp_limit, d.cpu_limit);
        assert_eq!(d.workers, 4);
    }

    #[test]
    fn power_maximum_and_soc_caps_elite6_gen3_4() {
        let mut input = base_input();
        input.power_mode = PowerMode::Maximum; // 8 потоков
        input.current_temp_tenths = Some(340);
        input.soc_profile = SocProfile::Snapdragon8Gen3;
        let g3 = compute_photo_flow(&input);
        assert_eq!(g3.cpu_limit, 8);
        assert_eq!(g3.soc_limit, 4);
        assert_eq!(g3.workers, 4);
        assert_eq!(g3.limiting_factor, FlowLimit::Soc);
        assert_eq!(g3.threads_per_worker, 2);

        input.soc_profile = SocProfile::Snapdragon8Elite;
        let elite = compute_photo_flow(&input);
        assert_eq!(elite.soc_limit, 6);
        assert_eq!(elite.workers, 6);
        assert_eq!(elite.limiting_factor, FlowLimit::Soc);
        assert_eq!(elite.threads_per_worker, 1); // floor(8/6)
    }

    #[test]
    fn ram_limit_math_and_unknown_or_insufficient() {
        // 100 MB на воркер.
        let cost = PhotoWorkerCost {
            bytes_per_pixel: 100.0,
            fixed_bytes: 0,
            pixels: 1_000_000,
        };
        let mut input = base_input();
        input.worker_cost = cost.clone();
        input.current_temp_tenths = Some(350);
        input.soc_profile = SocProfile::Generic; // cap 4

        // 640 MiB avail -> usable = 384 MiB - 128 MiB = 256 MiB -> 2 воркера.
        input.available_ram_bytes = Some(640 * 1024 * 1024);
        input.queued_photos = 10;
        let d = compute_photo_flow(&input);
        assert_eq!(d.ram_limit, 2);
        assert_eq!(d.workers, 2);
        assert_eq!(d.limiting_factor, FlowLimit::Ram);
        assert!(!d.ram_insufficient);

        // Совсем мало памяти -> минимум 1 воркер, флаг ram_insufficient.
        input.available_ram_bytes = Some(128 * 1024 * 1024);
        let d = compute_photo_flow(&input);
        assert_eq!(d.ram_limit, 1);
        assert!(d.ram_insufficient);
        assert_eq!(d.workers, 1);
        assert_eq!(d.threads_per_worker, 4);

        // Неизвестная RAM -> 1 воркер (консервативно).
        input.available_ram_bytes = None;
        let d = compute_photo_flow(&input);
        assert_eq!(d.ram_limit, 1);
        assert!(!d.ram_insufficient);
        assert_eq!(d.workers, 1);
    }

    #[test]
    fn queue_and_empty_cases() {
        let mut input = base_input();
        input.queued_photos = 2;
        let d = compute_photo_flow(&input);
        assert_eq!(d.workers, 2);
        assert_eq!(d.limiting_factor, FlowLimit::Queue);

        input.queued_photos = 0;
        let d = compute_photo_flow(&input);
        assert_eq!(d.workers, 0);
        assert_eq!(d.limiting_factor, FlowLimit::EmptyQueue);
        assert_eq!(d.threads_per_worker, 4);
    }

    #[test]
    fn power_mode_economy_gives_single_worker() {
        let mut input = base_input();
        input.power_mode = PowerMode::Economy;
        let d = compute_photo_flow(&input);
        assert_eq!(d.cpu_limit, 1);
        assert_eq!(d.workers, 1);
        assert_eq!(d.threads_per_worker, 1);
    }

    #[test]
    fn non_finite_cost_is_sanitized_and_does_not_panic() {
        let mut input = base_input();
        input.worker_cost = PhotoWorkerCost {
            bytes_per_pixel: f64::NAN,
            fixed_bytes: u64::MAX,
            pixels: 10_000_000,
        };
        let d = compute_photo_flow(&input);
        assert!(d.workers >= 1);
    }

    proptest! {
        #[test]
        fn invariants_hold(
            cores in 1u32..=16,
            mode in 0u8..5,
            ram in proptest::option::of(0u64..64 * 1024 * 1024 * 1024),
            temp in proptest::option::of(0i32..=700),
            queue in 0usize..=32,
            smart in proptest::bool::ANY,
            paused in proptest::bool::ANY,
            profile in prop_oneof![
                Just(SocProfile::Generic),
                Just(SocProfile::Snapdragon8Gen3),
                Just(SocProfile::Snapdragon8Elite)
            ],
        ) {
            let input = PhotoFlowInput {
                smart_enabled: smart,
                power_mode: PowerMode::from_u8(mode + 1).unwrap(),
                logical_cores: cores,
                available_ram_bytes: ram,
                current_temp_tenths: temp,
                thermal_policy: ThermalPolicy { enabled: true, stop_celsius: 45, resume_override_enabled: false, resume_celsius: 42 },
                thermal_paused: paused,
                soc_profile: profile,
                queued_photos: queue,
                worker_cost: PhotoWorkerCost { bytes_per_pixel: 8.0, fixed_bytes: 64 * 1024 * 1024, pixels: 12_000_000 },
            };
            let d = compute_photo_flow(&input);
            prop_assert!(d.workers <= cores);
            prop_assert!(d.workers <= d.cpu_limit);
            prop_assert!(d.workers <= d.ram_limit);
            prop_assert!(d.workers <= d.temp_limit);
            prop_assert!(d.workers <= d.soc_limit);
            prop_assert!(d.workers <= d.queue_limit);
            if !smart {
                prop_assert!(d.workers <= 1);
                if queue > 0 && !d.thermal_paused {
                    prop_assert_eq!(d.workers, 1);
                    prop_assert_eq!(d.threads_per_worker, d.cpu_limit);
                }
            }
            if paused || queue == 0 {
                prop_assert_eq!(d.workers, 0);
            }
            if d.workers > 1 {
                prop_assert!(d.threads_per_worker * d.workers <= d.cpu_limit);
                prop_assert_eq!(d.threads_per_worker, (d.cpu_limit / d.workers).max(1));
            }
            let json = serde_json::to_string(&d).unwrap();
            let back: PhotoFlowDecision = serde_json::from_str(&json).unwrap();
            prop_assert_eq!(d, back);
        }

        #[test]
        fn more_ram_never_reduces_workers(
            cores in 4u32..=16,
            ram_a in 256u64 * 1024 * 1024..8 * 1024 * 1024 * 1024,
            extra in 0u64..4 * 1024 * 1024 * 1024,
        ) {
            let mk = |ram| PhotoFlowInput { available_ram_bytes: Some(ram), current_temp_tenths: Some(350), queued_photos: 32, ..base_input() };
            let _ = cores;
            let a = compute_photo_flow(&mk(ram_a));
            let b = compute_photo_flow(&mk(ram_a + extra));
            prop_assert!(b.workers >= a.workers);
        }
    }
    #[test]
    fn smart_flow_decision_contract() {
        let mut input = base_input();
        input.current_temp_tenths = Some(350);
        let decision = compute_photo_flow(&input);
        assert_eq!(decision.workers, 4);
        assert_eq!(decision.threads_per_worker, 1);
        assert_eq!(decision.cpu_limit, 4);
        assert!(matches!(
            decision.limiting_factor,
            FlowLimit::Soc | FlowLimit::Cpu
        ));
        assert!(decision.reason.contains("Ограничение"));

        input.smart_enabled = false;
        let single = compute_photo_flow(&input);
        assert_eq!(single.workers, 1);
        assert_eq!(single.threads_per_worker, single.cpu_limit);
        assert_eq!(single.limiting_factor, FlowLimit::SmartOff);

        input.smart_enabled = true;
        input.thermal_paused = true;
        let paused = compute_photo_flow(&input);
        assert_eq!(paused.workers, 0);
        assert_eq!(paused.limiting_factor, FlowLimit::ThermalPause);

        input.thermal_paused = false;
        input.queued_photos = 0;
        let empty = compute_photo_flow(&input);
        assert_eq!(empty.workers, 0);
        assert_eq!(empty.limiting_factor, FlowLimit::EmptyQueue);
    }
    #[test]
    fn serde_worker_cost_fields_are_preserved() {
        let json = r#"{"smart_enabled":true,"power_mode":"balanced","logical_cores":8,"available_ram_bytes":8589934592,"current_temp_tenths":350,"thermal_policy":{"enabled":false,"stop_celsius":45,"resume_override_enabled":false,"resume_celsius":42},"thermal_paused":false,"soc_profile":"generic","queued_photos":2,"worker_cost":{"bytes_per_pixel":8.0,"fixed_bytes":67108864,"pixels":12000000}}"#;
        let input: PhotoFlowInput = serde_json::from_str(json).unwrap();
        assert_eq!(input.queued_photos, 2);
        assert_eq!(input.worker_cost.pixels, 12_000_000);
        let d = compute_photo_flow(&input);
        assert_eq!(d.workers, 2, "decision={d:?}");
    }
}
