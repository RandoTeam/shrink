//! Детекция дополнений видео по сводке ffprobe (шаг 16).
//!
//! Строит `FeaturePlan` через `shrink_core::resolve_video_features` (матрица
//! совместимости + политики), блокирует `Incompatible + Preserve` и проверяет
//! post-probe результата (`Preserved` присутствует, `Removed` отсутствует).

use std::collections::BTreeSet;

use shrink_core::model::VideoSettings;
use shrink_core::{
    FeatureId, FeatureOutcome, FeaturePlan, MediaItem, MediaKind, resolve_video_features,
};

use crate::VideoError;
use crate::hdr;
use crate::spherical;
use crate::verify::VideoProbe;

/// Возвращает исход `FeatureId` в плане (или `NotPresent`).
#[must_use]
pub fn outcome_of(plan: &FeaturePlan, feature: FeatureId) -> FeatureOutcome {
    plan.entries
        .iter()
        .find(|entry| entry.feature == feature)
        .map_or(FeatureOutcome::NotPresent, |entry| entry.outcome.clone())
}

/// Определяет дополнения видео по данным ffprobe.
#[must_use]
pub fn detect_video_features(probe: &VideoProbe) -> BTreeSet<FeatureId> {
    let mut features = BTreeSet::new();
    if hdr::is_hdr10(probe) {
        features.insert(FeatureId::Hdr10);
    }
    if hdr::is_hlg(probe) {
        features.insert(FeatureId::Hlg);
    }
    if hdr::has_mastering_metadata(probe) {
        features.insert(FeatureId::ColorTagsMastering);
    }
    if hdr::has_hdr10_plus(probe) {
        features.insert(FeatureId::Hdr10Plus);
    }
    if hdr::has_dolby_vision(probe) {
        features.insert(FeatureId::DolbyVision);
    }
    if spherical::has_spherical(probe) {
        features.insert(FeatureId::Spherical360);
    }
    if probe.audio_stream_indices.len() > 1 {
        features.insert(FeatureId::MultiAudioTracks);
    }
    let spatial = probe.audio_channels.iter().any(|channels| *channels > 2)
        || probe.audio_layouts.iter().any(|layout| {
            let lower = layout.to_ascii_lowercase();
            lower.contains("5.1") || lower.contains("7.1") || lower.contains("3.1")
        });
    if spatial {
        features.insert(FeatureId::SpatialAudio);
    }
    if !probe.subtitle_stream_indices.is_empty() {
        features.insert(FeatureId::Subtitles);
    }
    if probe.chapters > 0 {
        features.insert(FeatureId::Chapters);
    }
    if !probe.cover_stream_indices.is_empty() {
        features.insert(FeatureId::CoverArt);
    }
    features
}

fn item_from_probe(probe: &VideoProbe, features: &BTreeSet<FeatureId>) -> MediaItem {
    MediaItem {
        id: "source".to_owned(),
        uri: String::new(),
        kind: MediaKind::Video,
        display_name: String::new(),
        folder: String::new(),
        bucket: String::new(),
        capture_date_ms: 0,
        date_added_ms: 0,
        size_bytes: 0,
        width: probe.width.unwrap_or(0),
        height: probe.height.unwrap_or(0),
        duration_ms: (probe.duration_s.unwrap_or(0.0) * 1000.0) as u64,
        mime: String::new(),
        format: probe.format_name.clone().unwrap_or_default(),
        root_folder: None,
        companion_uris: Vec::new(),
        features: features.iter().copied().collect(),
    }
}

/// Строит `FeaturePlan` для видео; `Incompatible + Preserve` → `FeatureBlocked`.
pub fn plan_video(probe: &VideoProbe, settings: &VideoSettings) -> Result<FeaturePlan, VideoError> {
    plan_video_from_features(&detect_video_features(probe), probe, settings)
}

/// Чистая версия `plan_video` для тестов с произвольным набором дополнений.
pub fn plan_video_from_features(
    features: &BTreeSet<FeatureId>,
    probe: &VideoProbe,
    settings: &VideoSettings,
) -> Result<FeaturePlan, VideoError> {
    let item = item_from_probe(probe, features);
    let plan = resolve_video_features(std::slice::from_ref(&item), settings);
    if !plan.allowed {
        return Err(VideoError::FeatureBlocked(plan.reasons.join("; ")));
    }
    Ok(plan)
}

/// Post-probe: все `Preserved` найдены в результате, все `Removed` отсутствуют.
pub fn verify_plan_output(
    plan: &FeaturePlan,
    output_features: &BTreeSet<FeatureId>,
) -> Result<(), VideoError> {
    for entry in &plan.entries {
        match entry.outcome {
            FeatureOutcome::Preserved if !output_features.contains(&entry.feature) => {
                return Err(VideoError::Verification(format!(
                    "дополнение «{}» помечено Preserve, но post-probe не нашёл его в результате ({:?})",
                    entry.title, entry.feature
                )));
            }
            FeatureOutcome::Removed if output_features.contains(&entry.feature) => {
                return Err(VideoError::Verification(format!(
                    "дополнение «{}» помечено Remove, но post-probe всё ещё видит его в результате ({:?})",
                    entry.title, entry.feature
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use shrink_core::FeaturePolicy;

    use super::*;
    use shrink_core::model::{AudioSettings, BitDepth, Container, VideoEncoder, VideoRate};

    fn base_probe() -> VideoProbe {
        VideoProbe {
            format_name: Some("mov,mp4".to_owned()),
            duration_s: Some(2.0),
            video_streams: 1,
            video_codec: Some("h264".to_owned()),
            width: Some(320),
            height: Some(240),
            pix_fmt: Some("yuv420p".to_owned()),
            frame_count: 48,
            color_transfer: Some("bt709".to_owned()),
            audio_codecs: vec!["aac".to_owned()],
            audio_stream_indices: vec![1],
            audio_channels: vec![2],
            audio_layouts: vec!["stereo".to_owned()],
            ..VideoProbe::default()
        }
    }

    fn ten_bit_settings() -> VideoSettings {
        VideoSettings {
            encoder: VideoEncoder::SvtAv1,
            container: Container::Mp4,
            rate: VideoRate::Crf { crf: 30 },
            bit_depth: BitDepth::Ten,
            audio: AudioSettings {
                codec: shrink_core::AudioCodec::Copy,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        }
    }

    #[test]
    fn detects_all_video_features_from_probe() {
        let mut probe = base_probe();
        probe.color_transfer = Some("smpte2084".to_owned());
        probe.color_primaries = Some("bt2020".to_owned());
        probe.color_space = Some("bt2020nc".to_owned());
        probe.video_side_data_types = vec![
            "Mastering display metadata".to_owned(),
            "Content light level metadata".to_owned(),
            "HDR10+ Dynamic Metadata (SMPTE 2094-40)".to_owned(),
            "DOVI configuration record".to_owned(),
            "Spherical Mapping".to_owned(),
        ];
        probe.spherical_projection = Some("equirectangular".to_owned());
        probe.audio_stream_indices.push(2);
        probe.audio_codecs.push("aac".to_owned());
        probe.audio_channels.push(6);
        probe.audio_layouts.push("5.1".to_owned());
        probe.subtitle_stream_indices.push(3);
        probe.subtitle_codecs.push("subrip".to_owned());
        probe.chapters = 1;
        probe.cover_stream_indices.push(4);
        let features = detect_video_features(&probe);
        for expected in [
            FeatureId::Hdr10,
            FeatureId::ColorTagsMastering,
            FeatureId::Hdr10Plus,
            FeatureId::DolbyVision,
            FeatureId::Spherical360,
            FeatureId::MultiAudioTracks,
            FeatureId::SpatialAudio,
            FeatureId::Subtitles,
            FeatureId::Chapters,
            FeatureId::CoverArt,
        ] {
            assert!(
                features.contains(&expected),
                "нет {expected:?} в {features:?}"
            );
        }
        assert!(!features.contains(&FeatureId::Hlg));
    }

    #[test]
    fn hdr10plus_preserve_blocked_and_remove_allowed() {
        let mut probe = base_probe();
        probe.color_transfer = Some("smpte2084".to_owned());
        probe
            .video_side_data_types
            .push("HDR10+ Dynamic Metadata (SMPTE 2094-40)".to_owned());
        let settings = ten_bit_settings();
        let err = plan_video(&probe, &settings).unwrap_err();
        assert!(matches!(err, VideoError::FeatureBlocked(_)), "{err:?}");

        let mut policies = BTreeMap::new();
        policies.insert(FeatureId::Hdr10Plus, FeaturePolicy::Remove);
        let settings = VideoSettings {
            feature_policies: policies,
            ..ten_bit_settings()
        };
        let plan = plan_video(&probe, &settings).unwrap();
        assert_eq!(
            outcome_of(&plan, FeatureId::Hdr10Plus),
            FeatureOutcome::Removed
        );
    }

    #[test]
    fn hdr10_incompatible_with_8bit_and_preserved_with_10bit() {
        let mut probe = base_probe();
        probe.color_transfer = Some("smpte2084".to_owned());
        let eight = VideoSettings {
            bit_depth: BitDepth::Eight,
            ..ten_bit_settings()
        };
        assert!(matches!(
            plan_video(&probe, &eight),
            Err(VideoError::FeatureBlocked(_))
        ));
        let plan = plan_video(&probe, &ten_bit_settings()).unwrap();
        assert_eq!(
            outcome_of(&plan, FeatureId::Hdr10),
            FeatureOutcome::Preserved
        );
    }

    #[test]
    fn verify_plan_checks_preserved_and_removed() {
        let probe = base_probe();
        let settings = ten_bit_settings();
        let plan = plan_video(&probe, &settings).unwrap();
        assert!(verify_plan_output(&plan, &BTreeSet::new()).is_ok());

        let mut probe = base_probe();
        probe.subtitle_stream_indices.push(2);
        probe.subtitle_codecs.push("subrip".to_owned());
        let plan = plan_video(&probe, &settings).unwrap();
        let mut features = BTreeSet::new();
        features.insert(FeatureId::Subtitles);
        assert!(verify_plan_output(&plan, &features).is_ok());
        assert!(matches!(
            verify_plan_output(&plan, &BTreeSet::new()),
            Err(VideoError::Verification(_))
        ));
    }
}
