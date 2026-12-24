//! SoC-профили: определение Snapdragon 8 Elite (Gen 4) / Snapdragon 8 Gen 3,
//! топология ядер, план потоков/affinity и тюнинг кодеков.

use serde::{Deserialize, Serialize};

use crate::power::{PowerMode, threads_for_cores};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocProfile {
    #[default]
    Generic,
    Snapdragon8Gen3,
    Snapdragon8Elite,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocInfo {
    #[serde(default)]
    pub soc_model: String,
    #[serde(default)]
    pub hardware: String,
    #[serde(default)]
    pub board: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub logical_cores: u32,
    /// Максимальные частоты ядер (кГц) по индексу CPU; может быть короче/пусто.
    #[serde(default)]
    pub max_freq_khz: Vec<u32>,
    /// `cpu_capacity` из sysfs; может отсутствовать.
    #[serde(default)]
    pub capacities: Vec<u32>,
}

fn lower(s: &str) -> String {
    s.trim().to_lowercase()
}

fn has_phrase(hay: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| hay.contains(p))
}

fn has_token(hay: &str, tokens: &[&str]) -> bool {
    hay.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|t| tokens.contains(&t))
}

/// Определяет SoC-профиль только по явным шаблонам. Неизвестный SoC → `Generic`.
#[must_use]
pub fn detect_profile(info: &SocInfo) -> SocProfile {
    let model = lower(&info.soc_model);
    let hw = lower(&info.hardware);
    let board = lower(&info.board);
    let combined = format!("{model} {hw} {board}");

    // Snapdragon 8 Elite (Gen 4 / SM8750, кодовое имя sun).
    if has_phrase(&model, &["sm8750", "sm8750p", "snapdragon 8 elite"])
        || has_phrase(&hw, &["sm8750", "sm8750p"])
        || has_token(&board, &["sun"])
        || has_token(&hw, &["sun"])
        || has_phrase(&combined, &["snapdragon 8 elite", "sm8750", "sm8750p"])
    {
        return SocProfile::Snapdragon8Elite;
    }
    // Snapdragon 8 Gen 3 (SM8650, кодовое имя pineapple).
    if has_phrase(&model, &["sm8650", "sm8650p", "snapdragon 8 gen 3"])
        || has_phrase(&hw, &["sm8650", "sm8650p"])
        || has_token(&board, &["pineapple"])
        || has_token(&hw, &["pineapple"])
        || has_phrase(&combined, &["snapdragon 8 gen 3", "sm8650", "sm8650p"])
    {
        return SocProfile::Snapdragon8Gen3;
    }
    SocProfile::Generic
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreTopology {
    /// Индексы CPU (по возрастанию мощности).
    pub prime: Vec<u32>,
    pub performance: Vec<u32>,
    pub efficiency: Vec<u32>,
}

impl CoreTopology {
    #[must_use]
    pub fn all_ascending(&self) -> Vec<u32> {
        let mut all: Vec<u32> = self
            .efficiency
            .iter()
            .chain(self.performance.iter())
            .chain(self.prime.iter())
            .copied()
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    #[must_use]
    pub fn non_efficiency(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .performance
            .iter()
            .chain(self.prime.iter())
            .copied()
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

fn core_scores(info: &SocInfo) -> Vec<(u32, u32)> {
    let n = info.logical_cores.max(1);
    let mut scores = Vec::with_capacity(n as usize);
    for i in 0..n {
        let freq = info.max_freq_khz.get(i as usize).copied().unwrap_or(0);
        let cap = info.capacities.get(i as usize).copied().unwrap_or(0);
        let score = if cap > 0 {
            cap.saturating_mul(1000).saturating_add(freq / 1000)
        } else {
            freq
        };
        scores.push((i, score));
    }
    scores
}

/// Классификация ядер по профилю и доступным частотам/capacity.
/// Порядок индексов в sysfs предполагается little→big; при наличии частот
/// классификация идёт по score, иначе по индексам.
#[must_use]
pub fn core_topology(info: &SocInfo, profile: SocProfile) -> CoreTopology {
    let mut scores = core_scores(info);
    let n = scores.len();
    scores.sort_by_key(|(idx, score)| (*score, *idx));
    let indices: Vec<u32> = scores.iter().map(|(idx, _)| *idx).collect();

    match profile {
        SocProfile::Generic => {
            let mut performance = indices.clone();
            performance.sort_unstable();
            CoreTopology {
                prime: Vec::new(),
                performance,
                efficiency: Vec::new(),
            }
        }
        SocProfile::Snapdragon8Elite => {
            // 2 Oryon Prime (самые высокочастотные) + 6 Oryon Performance, little-кластера нет.
            let prime_count = if n >= 8 { 2 } else { n.min(2) };
            let split = n.saturating_sub(prime_count);
            let mut performance = indices[..split].to_vec();
            let mut prime = indices[split..].to_vec();
            performance.sort_unstable();
            prime.sort_unstable();
            CoreTopology {
                prime,
                performance,
                efficiency: Vec::new(),
            }
        }
        SocProfile::Snapdragon8Gen3 => {
            // 1 Cortex-X4 + 5 Cortex-A720 + 2 Cortex-A520.
            let prime_count = 1.min(n);
            let eff_count = 2.min(n.saturating_sub(prime_count));
            let perf_end = n.saturating_sub(prime_count);
            let mut efficiency = indices[..eff_count].to_vec();
            let mut performance = indices[eff_count..perf_end].to_vec();
            let mut prime = indices[perf_end..].to_vec();
            efficiency.sort_unstable();
            performance.sort_unstable();
            prime.sort_unstable();
            CoreTopology {
                prime,
                performance,
                efficiency,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelPlan {
    pub mode: PowerMode,
    pub threads: u32,
    /// Индексы CPU для фото-режима (наименее мощные первыми, маска = набор).
    pub photo_cores: Vec<u32>,
    /// Индексы CPU для видео: L3–L4 исключают efficiency-класс, если есть big-ядра.
    pub video_cores: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadPlan {
    pub profile: SocProfile,
    pub logical_cores: u32,
    pub levels: Vec<LevelPlan>,
}

fn sorted_by_score(info: &SocInfo) -> Vec<u32> {
    let mut scores = core_scores(info);
    scores.sort_by_key(|(idx, score)| (*score, *idx));
    scores.into_iter().map(|(idx, _)| idx).collect()
}

#[must_use]
pub fn thread_plan(info: &SocInfo, profile: SocProfile) -> ThreadPlan {
    let n = info.logical_cores.max(1);
    let topology = core_topology(info, profile);
    let ascending = sorted_by_score(info);
    let non_eff = topology.non_efficiency();
    let all = topology.all_ascending();
    let mut levels = Vec::with_capacity(5);

    for mode in PowerMode::ALL {
        let threads = threads_for_cores(mode, n);
        let l = (threads as usize).min(n as usize);

        let photo_cores = if l >= ascending.len() {
            let mut v = all.clone();
            v.sort_unstable();
            v
        } else {
            let mut v = ascending[..l].to_vec();
            v.sort_unstable();
            v
        };

        let video_cores = match mode {
            PowerMode::Economy | PowerMode::Light => {
                let mut v = ascending[..l].to_vec();
                v.sort_unstable();
                v
            }
            PowerMode::Balanced | PowerMode::Fast => {
                let base = if non_eff.is_empty() || non_eff.len() < l {
                    ascending.clone()
                } else {
                    non_eff.clone()
                };
                let mut v = base[..l.min(base.len())].to_vec();
                v.sort_unstable();
                v
            }
            PowerMode::Maximum => {
                let mut v = all.clone();
                v.sort_unstable();
                v
            }
        };

        levels.push(LevelPlan {
            mode,
            threads,
            photo_cores,
            video_cores,
        });
    }

    ThreadPlan {
        profile,
        logical_cores: n,
        levels,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocTuningProfile {
    pub profile: SocProfile,
    pub display_name: String,
    pub recommended_power_mode: PowerMode,
    pub max_photo_workers: u32,
    pub is_big_little: bool,
}

impl SocProfile {
    #[must_use]
    pub fn title_ru(self) -> &'static str {
        match self {
            Self::Generic => "Универсальный профиль",
            Self::Snapdragon8Gen3 => "Snapdragon 8 Gen 3",
            Self::Snapdragon8Elite => "Snapdragon 8 Elite (Gen 4)",
        }
    }

    #[must_use]
    pub fn recommended_power_mode(self) -> PowerMode {
        match self {
            Self::Snapdragon8Elite => PowerMode::Fast,
            Self::Snapdragon8Gen3 | Self::Generic => PowerMode::Balanced,
        }
    }

    #[must_use]
    pub fn max_photo_workers(self, logical_cores: u32) -> u32 {
        let n = logical_cores.max(1);
        match self {
            Self::Snapdragon8Elite => 6.min(n),
            Self::Snapdragon8Gen3 | Self::Generic => 4.min(n),
        }
    }

    #[must_use]
    pub fn is_big_little(self) -> bool {
        matches!(self, Self::Snapdragon8Gen3)
    }
}

#[must_use]
pub fn tuning_profile(profile: SocProfile, logical_cores: u32) -> SocTuningProfile {
    SocTuningProfile {
        profile,
        display_name: profile.title_ru().to_owned(),
        recommended_power_mode: profile.recommended_power_mode(),
        max_photo_workers: profile.max_photo_workers(logical_cores),
        is_big_little: profile.is_big_little(),
    }
}

/// Параметры SVT-AV1, добавляемые через `-svtav1-params` (для Generic — пусто,
/// чтобы не менять проверенное поведение). Ключи подтверждаются тестом на
/// реальном `ffmpeg -h encoder=libsvtav1`/кодировании.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvtAv1Tuning {
    pub lp: u32,
    pub pin: bool,
    pub tile_columns: Option<u8>,
    pub tile_rows: Option<u8>,
}

impl SvtAv1Tuning {
    #[must_use]
    pub fn param_string(&self) -> String {
        let mut parts = vec![
            format!("lp={}", self.lp.max(1)),
            format!("pin={}", u8::from(self.pin)),
        ];
        if let Some(tc) = self.tile_columns {
            parts.push(format!("tile-columns={tc}"));
        }
        if let Some(tr) = self.tile_rows {
            parts.push(format!("tile-rows={tr}"));
        }
        parts.join(":")
    }
}

/// Тюнинг SVT-AV1 для SoC-профиля. Для Generic — `None` (команда не меняется).
#[must_use]
pub fn svtav1_tuning(
    profile: SocProfile,
    threads: u32,
    width: u32,
    height: u32,
) -> Option<SvtAv1Tuning> {
    if profile == SocProfile::Generic {
        return None;
    }
    let lp = threads.max(1);
    // Крупные кадры выигрывают от нескольких tile-колонок/рядов на 8 ядрах.
    let tile_columns = if width >= 2560 { Some(1) } else { None };
    let tile_rows = if height >= 1440 { Some(1) } else { None };
    Some(SvtAv1Tuning {
        lp,
        pin: true,
        tile_columns,
        tile_rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(model: &str, board: &str, freqs: &[u32]) -> SocInfo {
        SocInfo {
            soc_model: model.to_owned(),
            hardware: "qcom".to_owned(),
            board: board.to_owned(),
            manufacturer: "Qualcomm".to_owned(),
            logical_cores: freqs.len() as u32,
            max_freq_khz: freqs.to_vec(),
            capacities: Vec::new(),
        }
    }

    fn gen3_info() -> SocInfo {
        // little (0,1) → perf (2..6) → prime (7), как в sysfs устройств.
        info(
            "SM8650",
            "pineapple",
            &[
                2_270_000, 2_270_000, 2_960_000, 2_960_000, 3_150_000, 3_150_000, 3_150_000,
                3_300_000,
            ],
        )
    }

    fn elite_info() -> SocInfo {
        info(
            "SM8750",
            "sun",
            &[
                3_530_000, 3_530_000, 3_530_000, 3_530_000, 3_530_000, 3_530_000, 4_320_000,
                4_320_000,
            ],
        )
    }

    #[test]
    fn detects_snapdragon_models_and_codenames() {
        assert_eq!(
            detect_profile(&info("SM8750", "unknown", &[])),
            SocProfile::Snapdragon8Elite
        );
        assert_eq!(
            detect_profile(&info("SM8750P", "unknown", &[])),
            SocProfile::Snapdragon8Elite
        );
        assert_eq!(
            detect_profile(&info("Snapdragon 8 Elite", "unknown", &[])),
            SocProfile::Snapdragon8Elite
        );
        assert_eq!(
            detect_profile(&info("unknown", "sun", &[])),
            SocProfile::Snapdragon8Elite
        );
        assert_eq!(
            detect_profile(&info("SM8650", "unknown", &[])),
            SocProfile::Snapdragon8Gen3
        );
        assert_eq!(
            detect_profile(&info("SM8650P", "unknown", &[])),
            SocProfile::Snapdragon8Gen3
        );
        assert_eq!(
            detect_profile(&info("Snapdragon 8 Gen 3", "unknown", &[])),
            SocProfile::Snapdragon8Gen3
        );
        assert_eq!(
            detect_profile(&info("unknown", "pineapple", &[])),
            SocProfile::Snapdragon8Gen3
        );
    }

    #[test]
    fn unknown_and_emulator_are_generic() {
        assert_eq!(
            detect_profile(&info("goldfish", "ranchu", &[])),
            SocProfile::Generic
        );
        assert_eq!(detect_profile(&info("", "", &[])), SocProfile::Generic);
        assert_eq!(
            detect_profile(&info("SM8550", "kalama", &[])),
            SocProfile::Generic
        );
        // Слово "sunny" не должно давать Elite.
        assert_eq!(
            detect_profile(&info("x", "sunny", &[])),
            SocProfile::Generic
        );
    }

    #[test]
    fn topology_for_gen3_and_elite() {
        let g3 = core_topology(&gen3_info(), SocProfile::Snapdragon8Gen3);
        assert_eq!(g3.prime, vec![7]);
        assert_eq!(g3.efficiency, vec![0, 1]);
        assert_eq!(g3.performance, vec![2, 3, 4, 5, 6]);

        let el = core_topology(&elite_info(), SocProfile::Snapdragon8Elite);
        assert_eq!(el.prime, vec![6, 7]);
        assert_eq!(el.efficiency, Vec::<u32>::new());
        assert_eq!(el.performance, vec![0, 1, 2, 3, 4, 5]);

        let generic = core_topology(&gen3_info(), SocProfile::Generic);
        assert!(generic.prime.is_empty());
        assert!(generic.efficiency.is_empty());
        assert_eq!(generic.performance, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn thread_plan_follows_power_gradation_and_affinity_policy() {
        let g3_plan = thread_plan(&gen3_info(), SocProfile::Snapdragon8Gen3);
        let threads: Vec<u32> = g3_plan.levels.iter().map(|l| l.threads).collect();
        assert_eq!(threads, vec![1, 2, 4, 6, 8]);
        // L1: одно наименее мощное ядро (little).
        assert_eq!(g3_plan.levels[0].photo_cores, vec![0]);
        assert_eq!(g3_plan.levels[0].video_cores, vec![0]);
        // L3/L4 для видео исключают efficiency-класс (0,1).
        for level_idx in [2usize, 3] {
            assert!(
                g3_plan.levels[level_idx]
                    .video_cores
                    .iter()
                    .all(|c| *c >= 2),
                "level {level_idx}"
            );
            assert_eq!(
                g3_plan.levels[level_idx].video_cores.len(),
                threads[level_idx] as usize
            );
            assert_eq!(
                g3_plan.levels[level_idx].video_cores.len(),
                threads[level_idx] as usize
            );
        }
        // L5 — все ядра.
        assert_eq!(g3_plan.levels[4].video_cores, vec![0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(g3_plan.levels[4].photo_cores, vec![0, 1, 2, 3, 4, 5, 6, 7]);

        let el_plan = thread_plan(&elite_info(), SocProfile::Snapdragon8Elite);
        assert_eq!(
            el_plan.levels.iter().map(|l| l.threads).collect::<Vec<_>>(),
            vec![1, 2, 4, 6, 8]
        );
        // Elite: без efficiency, L1 — одно из Oryon Performance (индекс 0), не Prime.
        assert_eq!(el_plan.levels[0].photo_cores, vec![0]);
        assert!(
            el_plan.levels[3].video_cores.iter().all(|c| *c < 6),
            "L4 Elite uses 6 performance cores"
        );
        assert_eq!(el_plan.levels[4].video_cores, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn thread_plan_invariants_for_arbitrary_core_counts() {
        for n in 1..=16u32 {
            let freqs: Vec<u32> = (0..n).map(|i| 1_500_000 + i * 100_000).collect();
            let i = info("x", "y", &freqs);
            for profile in [
                SocProfile::Generic,
                SocProfile::Snapdragon8Gen3,
                SocProfile::Snapdragon8Elite,
            ] {
                let p = thread_plan(&i, profile);
                assert_eq!(p.levels.len(), 5);
                for level in &p.levels {
                    assert_eq!(level.threads, threads_for_cores(level.mode, n));
                    assert!(level.photo_cores.len() <= n as usize);
                    assert!(level.video_cores.len() <= n as usize);
                    assert!(level.photo_cores.iter().all(|c| *c < n));
                    assert!(level.video_cores.iter().all(|c| *c < n));
                }
                assert_eq!(p.levels[4].threads, n);
            }
        }
    }

    #[test]
    fn tuning_profile_recommendations_and_caps() {
        let el = tuning_profile(SocProfile::Snapdragon8Elite, 8);
        assert_eq!(el.max_photo_workers, 6);
        assert_eq!(el.recommended_power_mode, PowerMode::Fast);
        assert!(!el.is_big_little);
        let g3 = tuning_profile(SocProfile::Snapdragon8Gen3, 8);
        assert_eq!(g3.max_photo_workers, 4);
        assert_eq!(g3.recommended_power_mode, PowerMode::Balanced);
        assert!(g3.is_big_little);
        let generic = tuning_profile(SocProfile::Generic, 8);
        assert_eq!(generic.max_photo_workers, 4);
        assert_eq!(SocProfile::Generic.max_photo_workers(2), 2);
    }

    #[test]
    fn svt_tuning_only_for_soc_profiles_and_well_formed() {
        assert!(svtav1_tuning(SocProfile::Generic, 4, 3840, 2160).is_none());
        let t = svtav1_tuning(SocProfile::Snapdragon8Elite, 6, 3840, 2160).unwrap();
        assert_eq!(t.param_string(), "lp=6:pin=1:tile-columns=1:tile-rows=1");
        let small = svtav1_tuning(SocProfile::Snapdragon8Gen3, 2, 1280, 720).unwrap();
        assert_eq!(small.param_string(), "lp=2:pin=1");
        let tiny = svtav1_tuning(SocProfile::Snapdragon8Gen3, 1, 640, 480).unwrap();
        assert_eq!(tiny.param_string(), "lp=1:pin=1");
    }

    #[test]
    fn serde_roundtrip() {
        let p = SocProfile::Snapdragon8Elite;
        assert_eq!(serde_json::to_string(&p).unwrap(), "\"snapdragon8_elite\"");
        let plan = thread_plan(&elite_info(), SocProfile::Snapdragon8Elite);
        let text = serde_json::to_string(&plan).unwrap();
        let back: ThreadPlan = serde_json::from_str(&text).unwrap();
        assert_eq!(plan, back);
    }
    #[test]
    fn soc_profile_detection_and_tuning_contract() {
        let elite = detect_profile(&info("SM8750", "qcom", &[4_320_000; 8]));
        assert_eq!(elite, SocProfile::Snapdragon8Elite);
        let gen3 = detect_profile(&info("SM8650", "pineapple", &[2_960_000; 8]));
        assert_eq!(gen3, SocProfile::Snapdragon8Gen3);
        assert_eq!(
            detect_profile(&info("goldfish", "ranchu", &[])),
            SocProfile::Generic
        );
        assert_eq!(elite.max_photo_workers(8), 6);
        assert_eq!(gen3.max_photo_workers(8), 4);
        assert_eq!(SocProfile::Generic.max_photo_workers(8), 4);
        let elite_tuning = tuning_profile(elite, 8);
        assert_eq!(elite_tuning.recommended_power_mode, PowerMode::Fast);
        assert_eq!(elite_tuning.max_photo_workers, 6);
        assert!(svtav1_tuning(elite, 4, 3840, 2160).is_some());
        assert!(svtav1_tuning(gen3, 4, 1920, 1080).is_some());
        assert!(svtav1_tuning(SocProfile::Generic, 4, 3840, 2160).is_none());
        let plan = thread_plan(&info("SM8750", "qcom", &[4_320_000; 8]), elite);
        assert_eq!(plan.levels.len(), 5);
        assert_eq!(plan.levels[0].threads, 1);
        assert_eq!(plan.levels[4].threads, 8);
        assert_eq!(plan.levels[4].photo_cores, vec![0, 1, 2, 3, 4, 5, 6, 7]);
    }
}
