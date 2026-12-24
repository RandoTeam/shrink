//! Политики сохранения/удаления дополнений видео в аргументах FFmpeg (шаг 16).
//!
//! Матрица совместимости и `FeaturePlan` живут в `shrink-core`; здесь —
//! проверка реализуемости выбранного пути и перенос решений плана в `-map`,
//! `-map_chapters`, `-c:s`, обложку, downmix пространственного звука,
//! цветовые теги и spherical-метаданные.

use shrink_core::model::{AudioCodec, Container, VideoSettings};
use shrink_core::{FeatureId, FeatureOutcome, FeaturePlan};

use crate::VideoError;
use crate::features::outcome_of;
use crate::hdr;
use crate::verify::VideoProbe;

/// Проверяет, что выбранный формат/настройки реально умеют применить политику
/// дополнений; иначе — типизированный `Unsupported` (без тихой потери).
pub fn validate_capabilities(
    plan: &FeaturePlan,
    settings: &VideoSettings,
    probe: &VideoProbe,
) -> Result<(), VideoError> {
    let hdr_removed = [
        FeatureId::Hdr10,
        FeatureId::Hlg,
        FeatureId::ColorTagsMastering,
    ]
    .iter()
    .any(|feature| outcome_of(plan, *feature) == FeatureOutcome::Removed);
    if hdr_removed
        && (hdr::is_hdr10(probe) || hdr::is_hlg(probe) || hdr::has_mastering_metadata(probe))
    {
        return Err(VideoError::Unsupported(
            "удаление HDR10/HLG/mastering-метаданных требует HDR→SDR tone-mapping и не реализовано в текущей сборке; выберите 10-бит и «Сохранить» или исключите файл".to_owned(),
        ));
    }
    if outcome_of(plan, FeatureId::SpatialAudio) == FeatureOutcome::Removed
        && settings.audio.codec == AudioCodec::Copy
    {
        return Err(VideoError::Unsupported(
            "удаление пространственного звука (downmix в стерео) требует перекодирования аудио: выберите Opus или AAC вместо Copy".to_owned(),
        ));
    }
    if outcome_of(plan, FeatureId::Spherical360) == FeatureOutcome::Removed
        && !matches!(settings.container, Container::Mp4)
    {
        return Err(VideoError::Unsupported(
            "удаление 360°/spherical-метаданных реализовано только для MP4 (в MKV/WebM muxer сохраняет projection); выберите MP4 или «Сохранить»".to_owned(),
        ));
    }
    if outcome_of(plan, FeatureId::CoverArt) == FeatureOutcome::Preserved
        && !matches!(settings.container, Container::Mp4)
    {
        return Err(VideoError::Unsupported(
            "сохранение обложки (attached picture) реализовано только для MP4; выберите MP4 или «Убрать»".to_owned(),
        ));
    }
    for feature in [FeatureId::Hdr10Plus, FeatureId::DolbyVision] {
        if outcome_of(plan, feature) == FeatureOutcome::Preserved {
            return Err(VideoError::Unsupported(format!(
                "сохранение {feature:?} в текущей связке encoder+muxer не подтверждено"
            )));
        }
    }
    Ok(())
}

fn map_pair(args: &mut Vec<String>, value: impl Into<String>) {
    args.push("-map".to_owned());
    args.push(value.into());
}

fn push_pair(args: &mut Vec<String>, key: &str, value: impl Into<String>) {
    args.push(key.to_owned());
    args.push(value.into());
}

/// Добавляет `-map`/`-map_chapters`/`-map_metadata`/`-c:s` по `FeaturePlan`.
pub fn append_mapping_args(
    args: &mut Vec<String>,
    settings: &VideoSettings,
    probe: &VideoProbe,
    plan: &FeaturePlan,
) {
    // Основной видеопоток: `V` исключает attached pictures (обложки).
    map_pair(args, "0:V:0");
    if outcome_of(plan, FeatureId::CoverArt) == FeatureOutcome::Preserved {
        for index in &probe.cover_stream_indices {
            map_pair(args, format!("0:{index}"));
        }
    }
    if outcome_of(plan, FeatureId::MultiAudioTracks) == FeatureOutcome::Removed {
        map_pair(args, "0:a:0?");
    } else {
        map_pair(args, "0:a?");
    }
    if matches!(settings.container, Container::Mkv | Container::Mp4)
        && outcome_of(plan, FeatureId::Subtitles) != FeatureOutcome::Removed
    {
        map_pair(args, "0:s?");
        if matches!(settings.container, Container::Mkv) {
            push_pair(args, "-c:s", "copy");
        } else {
            push_pair(args, "-c:s", "mov_text");
        }
    }
    if outcome_of(plan, FeatureId::Chapters) == FeatureOutcome::Removed {
        push_pair(args, "-map_chapters", "-1");
    } else {
        push_pair(args, "-map_chapters", "0");
    }
    push_pair(args, "-map_metadata", "0");
}

/// Добавляет потоковые/цветовые/специальные опции после кодеков.
pub fn append_stream_overrides(
    args: &mut Vec<String>,
    settings: &VideoSettings,
    probe: &VideoProbe,
    plan: &FeaturePlan,
) {
    if outcome_of(plan, FeatureId::CoverArt) == FeatureOutcome::Preserved {
        let cover_count = probe.cover_stream_indices.len();
        for position in 1..=cover_count {
            push_pair(args, &format!("-c:v:{position}"), "copy");
            push_pair(args, &format!("-disposition:v:{position}"), "attached_pic");
        }
    }
    if outcome_of(plan, FeatureId::SpatialAudio) == FeatureOutcome::Removed {
        push_pair(args, "-ac", "2");
    }
    if outcome_of(plan, FeatureId::Spherical360) == FeatureOutcome::Preserved
        && matches!(settings.container, Container::Mp4)
    {
        // movenc пишет sv3d только при strict <= unofficial.
        push_pair(args, "-strict", "unofficial");
    }
    for (flag, value) in hdr::color_tag_args(probe) {
        push_pair(args, &flag, value);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use shrink_core::FeaturePolicy;
    use shrink_core::model::{AudioSettings, BitDepth, VideoEncoder, VideoRate};

    use super::*;
    use crate::features::{detect_video_features, plan_video};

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

    fn settings(container: Container, audio: AudioCodec) -> VideoSettings {
        VideoSettings {
            encoder: VideoEncoder::SvtAv1,
            container,
            rate: VideoRate::Crf { crf: 30 },
            bit_depth: BitDepth::Ten,
            audio: AudioSettings {
                codec: audio,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        }
    }

    #[test]
    fn mapping_args_follow_multi_audio_subtitles_chapters_policies() {
        let mut probe = base_probe();
        probe.audio_stream_indices.push(2);
        probe.audio_codecs.push("aac".to_owned());
        probe.subtitle_stream_indices.push(3);
        probe.subtitle_codecs.push("subrip".to_owned());
        probe.chapters = 1;
        let s = settings(Container::Mkv, AudioCodec::Copy);
        let plan = plan_video(&probe, &s).unwrap();
        let mut args = Vec::new();
        append_mapping_args(&mut args, &s, &probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-map", "0:V:0"]));
        assert!(args.windows(2).any(|w| w == ["-map", "0:a?"]));
        assert!(args.windows(2).any(|w| w == ["-map", "0:s?"]));
        assert!(args.windows(2).any(|w| w == ["-c:s", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-map_chapters", "0"]));

        let mut policies = BTreeMap::new();
        policies.insert(FeatureId::MultiAudioTracks, FeaturePolicy::Remove);
        policies.insert(FeatureId::Subtitles, FeaturePolicy::Remove);
        policies.insert(FeatureId::Chapters, FeaturePolicy::Remove);
        let removed = VideoSettings {
            feature_policies: policies,
            ..s.clone()
        };
        let plan = plan_video(&probe, &removed).unwrap();
        let mut args = Vec::new();
        append_mapping_args(&mut args, &removed, &probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-map", "0:a:0?"]));
        assert!(!args.windows(2).any(|w| w == ["-map", "0:a?"]));
        assert!(!args.windows(2).any(|w| w == ["-map", "0:s?"]));
        assert!(args.windows(2).any(|w| w == ["-map_chapters", "-1"]));
    }

    #[test]
    fn spatial_remove_requires_reencode_and_cover_preserve_only_mp4() {
        let mut probe = base_probe();
        probe.audio_channels = vec![6];
        probe.audio_layouts = vec!["5.1".to_owned()];
        let copy = settings(Container::Mp4, AudioCodec::Copy);
        let mut policies = BTreeMap::new();
        policies.insert(FeatureId::SpatialAudio, FeaturePolicy::Remove);
        let remove_copy = VideoSettings {
            feature_policies: policies.clone(),
            ..copy
        };
        let plan = plan_video(&probe, &remove_copy).unwrap();
        assert!(matches!(
            validate_capabilities(&plan, &remove_copy, &probe),
            Err(VideoError::Unsupported(_))
        ));

        let opus = settings(Container::Mp4, AudioCodec::Opus);
        let remove_opus = VideoSettings {
            feature_policies: policies,
            ..opus
        };
        let plan = plan_video(&probe, &remove_opus).unwrap();
        validate_capabilities(&plan, &remove_opus, &probe).unwrap();
        let mut args = Vec::new();
        append_stream_overrides(&mut args, &remove_opus, &probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-ac", "2"]));

        let mut cover_probe = base_probe();
        cover_probe.cover_stream_indices.push(2);
        let mkv = settings(Container::Mkv, AudioCodec::Copy);
        let plan = plan_video(&cover_probe, &mkv).unwrap();
        assert!(detect_video_features(&cover_probe).contains(&FeatureId::CoverArt));
        assert!(matches!(
            validate_capabilities(&plan, &mkv, &cover_probe),
            Err(VideoError::Unsupported(_))
        ));
        let mp4 = settings(Container::Mp4, AudioCodec::Copy);
        let plan = plan_video(&cover_probe, &mp4).unwrap();
        validate_capabilities(&plan, &mp4, &cover_probe).unwrap();
        let mut args = Vec::new();
        append_mapping_args(&mut args, &mp4, &cover_probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-map", "0:2"]));
        append_stream_overrides(&mut args, &mp4, &cover_probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-c:v:1", "copy"]));
        assert!(
            args.windows(2)
                .any(|w| w == ["-disposition:v:1", "attached_pic"])
        );
    }

    #[test]
    fn spherical_mp4_gets_strict_and_color_args() {
        let mut probe = base_probe();
        probe.spherical_projection = Some("equirectangular".to_owned());
        probe
            .video_side_data_types
            .push("Spherical Mapping".to_owned());
        probe.color_primaries = Some("bt709".to_owned());
        probe.color_space = Some("bt709".to_owned());
        probe.color_range = Some("tv".to_owned());
        let s = settings(Container::Mp4, AudioCodec::Copy);
        let plan = plan_video(&probe, &s).unwrap();
        validate_capabilities(&plan, &s, &probe).unwrap();
        let mut args = Vec::new();
        append_stream_overrides(&mut args, &s, &probe, &plan);
        assert!(args.windows(2).any(|w| w == ["-strict", "unofficial"]));
        assert!(args.windows(2).any(|w| w == ["-color_primaries", "bt709"]));
        let mut policies = BTreeMap::new();
        policies.insert(FeatureId::Spherical360, FeaturePolicy::Remove);
        let removed = VideoSettings {
            feature_policies: policies,
            ..s
        };
        let plan = plan_video(&probe, &removed).unwrap();
        validate_capabilities(&plan, &removed, &probe).unwrap();
        let mut args = Vec::new();
        append_stream_overrides(&mut args, &removed, &probe, &plan);
        assert!(!args.windows(2).any(|w| w == ["-strict", "unofficial"]));
        let mkv = settings(Container::Mkv, AudioCodec::Copy);
        let mkv_plan = plan_video(&probe, &mkv).unwrap();
        validate_capabilities(&mkv_plan, &mkv, &probe).unwrap();
        let mut args = Vec::new();
        append_stream_overrides(&mut args, &mkv, &probe, &mkv_plan);
        assert!(!args.windows(2).any(|w| w == ["-strict", "unofficial"]));

        let mut policies = BTreeMap::new();
        policies.insert(FeatureId::Spherical360, FeaturePolicy::Remove);
        let mkv_removed = VideoSettings {
            feature_policies: policies,
            ..mkv
        };
        let mkv_removed_plan = plan_video(&probe, &mkv_removed).unwrap();
        assert!(matches!(
            validate_capabilities(&mkv_removed_plan, &mkv_removed, &probe),
            Err(VideoError::Unsupported(_))
        ));
    }
}
