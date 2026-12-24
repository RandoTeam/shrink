//! SoC-профили: определение, топология, план потоков и тюнинг.

use serde::Serialize;
use shrink_pipeline::{
    SocInfo, SocProfile, SocTuningProfile, ThreadPlan, detect_profile, thread_plan, tuning_profile,
};

use crate::api::{FfiError, parse_json, to_json};

#[derive(Debug, Serialize)]
struct SocResolution {
    info: SocInfo,
    profile: SocProfile,
    tuning: SocTuningProfile,
    thread_plan: ThreadPlan,
}

/// Определяет профиль SoC по `SocInfo` и возвращает тюнинг и план потоков.
///
/// Вход: JSON `SocInfo` (`soc_model`, `hardware`, `board`, `manufacturer`,
/// `logical_cores`, `max_freq_khz`, `capacities`); выход: JSON
/// `{info, profile, tuning, thread_plan}`. Неизвестный SoC/эмулятор → `generic`.
#[uniffi::export]
pub fn resolve_soc_profile(soc_info_json: String) -> Result<String, FfiError> {
    let info: SocInfo = parse_json("resolve_soc_profile", &soc_info_json)?;
    let profile = detect_profile(&info);
    let logical_cores = info.logical_cores.max(1);
    let tuning = tuning_profile(profile, logical_cores);
    let plan = thread_plan(&info, profile);
    let resolution = SocResolution {
        info,
        profile,
        tuning,
        thread_plan: plan,
    };
    to_json(&resolution)
}

/// Удобная обёртка: только профиль (`generic | snapdragon8_gen3 | snapdragon8_elite`).
#[uniffi::export]
pub fn detect_soc_profile(soc_info_json: String) -> Result<String, FfiError> {
    let info: SocInfo = parse_json("detect_soc_profile", &soc_info_json)?;
    let profile = detect_profile(&info);
    to_json(&profile)
}
