//! Матрица совместимости «дополнение × выход» и разрешение политик.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::features::{
    FeatureCompat, FeatureId, FeatureOutcome, FeaturePolicy, applicable_features,
};
use crate::model::{
    AudioCodec, BitDepth, Container, MediaItem, MediaKind, OutputProfile, PhotoCodec, VideoEncoder,
};

#[must_use]
#[allow(clippy::match_same_arms)] // HDR10+/DV намеренно перечислены отдельно от wildcard
pub fn compat(feature: FeatureId, output: &OutputProfile) -> FeatureCompat {
    use FeatureCompat::{Convertible, Incompatible, Lossless};
    use PhotoCodec::{Avif, Gif, Heic, Jpeg, Jxl, Png, Tiff, Webp};

    match output {
        OutputProfile::Photo { codec } => {
            if !feature.is_photo() {
                return Incompatible;
            }
            let codec = *codec;
            match feature {
                // Фактически реализован только JPEG-путь (встроенный MP4 после EOI /
                // libultrahdr); остальные кодеки блокируются при Preserve, а не падают
                // неожиданным Unsupported (G5.3).
                FeatureId::MotionPhoto => match codec {
                    Jpeg => Convertible,
                    _ => Incompatible,
                },
                FeatureId::UltraHdrGainmap | FeatureId::HdrGainmapProxdr => match codec {
                    Jpeg => Convertible,
                    _ => Incompatible,
                },
                FeatureId::IccProfile => match codec {
                    Jxl | Avif | Webp | Heic | Jpeg | Png | Tiff => Lossless,
                    Gif | crate::model::PhotoCodec::Bmp => Incompatible,
                },
                FeatureId::ExifXmp | FeatureId::GpsLocation => match codec {
                    Jxl | Avif | Webp | Heic | Jpeg | Png | Tiff => Convertible,
                    Gif | crate::model::PhotoCodec::Bmp => Incompatible,
                },
                // Анимированные AVIF/HEIC/JXL не реализованы: Preserve блокируется.
                FeatureId::AnimatedImage => match codec {
                    Webp | Gif | Png => Convertible,
                    Jxl | Avif | Heic | Jpeg | crate::model::PhotoCodec::Bmp | Tiff => Incompatible,
                },
                FeatureId::AlphaChannel => match codec {
                    Jxl | Avif | Webp | Heic | Png | Gif | Tiff => Convertible,
                    Jpeg | crate::model::PhotoCodec::Bmp => Incompatible,
                },
                // Видео-дополнения к фото не применимы (отфильтрованы выше).
                _ => Incompatible,
            }
        }
        OutputProfile::Video {
            encoder,
            container,
            bit_depth,
            audio,
        } => {
            if !feature.is_video() {
                return Incompatible;
            }
            let ten_bit = *bit_depth == BitDepth::Ten;
            match feature {
                FeatureId::Hdr10 | FeatureId::Hlg | FeatureId::ColorTagsMastering => {
                    if ten_bit {
                        Convertible
                    } else {
                        Incompatible
                    }
                }
                // HDR10+ и Dolby Vision включаются только после подтверждения реальным probe;
                // до подтверждения — честный Incompatible, чтобы не терять молча.
                FeatureId::Hdr10Plus | FeatureId::DolbyVision => Incompatible,
                FeatureId::Spherical360 | FeatureId::Chapters => Convertible,
                FeatureId::SpatialAudio => {
                    if matches!(audio, AudioCodec::Copy) && !matches!(container, Container::Webm) {
                        Convertible
                    } else {
                        Incompatible
                    }
                }
                FeatureId::MultiAudioTracks => {
                    if matches!(container, Container::Mkv | Container::Mp4) {
                        Convertible
                    } else {
                        Incompatible
                    }
                }
                FeatureId::Subtitles => {
                    if matches!(container, Container::Mkv | Container::Mp4)
                        && matches!(encoder, VideoEncoder::SvtAv1 | VideoEncoder::AomAv1)
                    {
                        Convertible
                    } else {
                        Incompatible
                    }
                }
                FeatureId::CoverArt => {
                    if matches!(container, Container::Mkv | Container::Mp4) {
                        Convertible
                    } else {
                        Incompatible
                    }
                }
                _ => Incompatible,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureEntry {
    pub feature: FeatureId,
    pub title: String,
    pub present_count: usize,
    pub total_count: usize,
    pub affected_file_ids: Vec<String>,
    pub compat: FeatureCompat,
    pub policy: FeaturePolicy,
    pub outcome: FeatureOutcome,
    /// `true`, если в выбранных файлах есть это дополнение: только тогда переключатель активен.
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeaturePlan {
    pub output: OutputProfile,
    pub total_files: usize,
    pub entries: Vec<FeatureEntry>,
    /// `false`, если есть `Incompatible + Preserve` среди присутствующих дополнений.
    pub allowed: bool,
    pub blocked_file_ids: Vec<String>,
    pub blocked_features: Vec<FeatureId>,
    pub reasons: Vec<String>,
}

/// Считает счётчики дополнений по выбранным файлам и определяет,
/// можно ли запускать конвертацию с данными политиками.
#[must_use]
pub fn resolve_features(
    items: &[MediaItem],
    output: &OutputProfile,
    policies: &BTreeMap<FeatureId, FeaturePolicy>,
) -> FeaturePlan {
    let target_kind = match output {
        OutputProfile::Photo { .. } => MediaKind::Photo,
        OutputProfile::Video { .. } => MediaKind::Video,
    };
    let kind_items: Vec<&MediaItem> = items.iter().filter(|i| i.kind == target_kind).collect();
    let total_files = kind_items.len();

    let mut entries = Vec::new();
    let mut blocked_file_ids: Vec<String> = Vec::new();
    let mut blocked_features = Vec::new();
    let mut reasons = Vec::new();

    for feature in FeatureId::ALL
        .into_iter()
        .filter(|f| f.applies_to(target_kind))
    {
        let mut affected: Vec<String> = Vec::new();
        for item in &kind_items {
            if applicable_features(item).contains(&feature) {
                affected.push(item.id.clone());
            }
        }
        affected.sort();
        affected.dedup();
        let present_count = affected.len();
        let policy = policies.get(&feature).copied().unwrap_or_default();
        let compat = compat(feature, output);
        let outcome = if present_count == 0 {
            FeatureOutcome::NotPresent
        } else if policy == FeaturePolicy::Remove {
            FeatureOutcome::Removed
        } else if compat == FeatureCompat::Incompatible {
            blocked_file_ids.extend(affected.iter().cloned());
            blocked_features.push(feature);
            reasons.push(format!(
                "{}: выбранный формат не поддерживает дополнение, но оно помечено «Сохранить» ({} файл.)",
                feature.title_ru(),
                present_count
            ));
            FeatureOutcome::Blocked
        } else {
            FeatureOutcome::Preserved
        };
        entries.push(FeatureEntry {
            feature,
            title: feature.title_ru().to_owned(),
            present_count,
            total_count: total_files,
            affected_file_ids: affected,
            compat,
            policy,
            outcome,
            available: present_count > 0,
        });
    }

    blocked_file_ids.sort();
    blocked_file_ids.dedup();
    let allowed = blocked_features.is_empty();
    FeaturePlan {
        output: *output,
        total_files,
        entries,
        allowed,
        blocked_file_ids,
        blocked_features,
        reasons,
    }
}

/// Итоговые политики для фото: явные `strip_metadata`/`strip_gps` перекрывают карту политик.
#[must_use]
pub fn effective_photo_policies(
    settings: &crate::model::PhotoSettings,
) -> BTreeMap<FeatureId, FeaturePolicy> {
    let mut policies = settings.feature_policies.clone();
    if settings.strip_metadata {
        for feature in [
            FeatureId::IccProfile,
            FeatureId::ExifXmp,
            FeatureId::GpsLocation,
        ] {
            policies.insert(feature, FeaturePolicy::Remove);
        }
    }
    if settings.strip_gps {
        policies.insert(FeatureId::GpsLocation, FeaturePolicy::Remove);
    }
    policies
}

/// Удобная обёртка для фото-настроек.
#[must_use]
pub fn resolve_photo_features(
    items: &[MediaItem],
    settings: &crate::model::PhotoSettings,
) -> FeaturePlan {
    let policies = effective_photo_policies(settings);
    resolve_features(items, &OutputProfile::from(settings), &policies)
}

/// Удобная обёртка для видео-настроек.
#[must_use]
pub fn resolve_video_features(
    items: &[MediaItem],
    settings: &crate::model::VideoSettings,
) -> FeaturePlan {
    resolve_features(
        items,
        &OutputProfile::from(settings),
        &settings.feature_policies,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::FeatureId::*;

    fn photo(id: &str, features: Vec<FeatureId>) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: String::new(),
            kind: MediaKind::Photo,
            display_name: format!("{id}.jpg"),
            folder: "Pictures/1".to_owned(),
            bucket: "1".to_owned(),
            capture_date_ms: 1_700_000_000_000,
            date_added_ms: 1_700_000_000_000,
            size_bytes: 1_000_000,
            width: 4000,
            height: 3000,
            duration_ms: 0,
            mime: "image/jpeg".to_owned(),
            format: "jpg".to_owned(),
            root_folder: Some("Pictures".to_owned()),
            companion_uris: Vec::new(),
            features,
        }
    }

    fn video(id: &str, features: Vec<FeatureId>) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: String::new(),
            kind: MediaKind::Video,
            display_name: format!("{id}.mp4"),
            folder: "Movies/2".to_owned(),
            bucket: "2".to_owned(),
            capture_date_ms: 0,
            date_added_ms: 1_700_000_000_000,
            size_bytes: 50_000_000,
            width: 3840,
            height: 2160,
            duration_ms: 60_000,
            mime: "video/mp4".to_owned(),
            format: "mp4".to_owned(),
            root_folder: Some("Movies".to_owned()),
            companion_uris: Vec::new(),
            features,
        }
    }

    #[test]
    fn features_counts_and_zero_count_disabled() {
        let items = vec![
            photo("a", vec![UltraHdrGainmap, IccProfile]),
            photo("b", vec![IccProfile]),
            photo("c", vec![]),
        ];
        let plan = resolve_features(
            &items,
            &OutputProfile::Photo {
                codec: PhotoCodec::Avif,
            },
            &BTreeMap::new(),
        );
        let jxl = plan
            .entries
            .iter()
            .find(|e| e.feature == UltraHdrGainmap)
            .unwrap();
        assert_eq!(jxl.present_count, 1);
        assert_eq!(jxl.total_count, 3);
        assert!(jxl.available);
        let motion = plan
            .entries
            .iter()
            .find(|e| e.feature == MotionPhoto)
            .unwrap();
        assert_eq!(motion.present_count, 0);
        assert!(!motion.available);
        assert_eq!(motion.outcome, FeatureOutcome::NotPresent);
        let icc = plan
            .entries
            .iter()
            .find(|e| e.feature == IccProfile)
            .unwrap();
        assert_eq!(icc.present_count, 2);
    }

    #[test]
    fn features_incompatible_plus_preserve_blocks_until_removed() {
        let items = vec![photo("a", vec![MotionPhoto])];
        let output = OutputProfile::Photo {
            codec: PhotoCodec::Avif,
        };
        let plan = resolve_features(&items, &output, &BTreeMap::new());
        assert!(!plan.allowed);
        assert_eq!(plan.blocked_features, vec![MotionPhoto]);
        assert_eq!(plan.blocked_file_ids, vec!["a".to_owned()]);
        assert!(plan.reasons[0].contains("не поддерживает"));

        let mut policies = BTreeMap::new();
        policies.insert(MotionPhoto, FeaturePolicy::Remove);
        let plan = resolve_features(&items, &output, &policies);
        assert!(plan.allowed);
        let entry = plan
            .entries
            .iter()
            .find(|e| e.feature == MotionPhoto)
            .unwrap();
        assert_eq!(entry.outcome, FeatureOutcome::Removed);
    }

    #[test]
    fn features_compatible_feature_is_preserved_by_default() {
        let items = vec![photo("a", vec![UltraHdrGainmap])];
        let plan = resolve_features(
            &items,
            &OutputProfile::Photo {
                codec: PhotoCodec::Jpeg,
            },
            &BTreeMap::new(),
        );
        assert!(plan.allowed);
        let entry = plan
            .entries
            .iter()
            .find(|e| e.feature == UltraHdrGainmap)
            .unwrap();
        assert_eq!(entry.outcome, FeatureOutcome::Preserved);
        assert_eq!(entry.compat, FeatureCompat::Convertible);
    }

    #[test]
    fn features_unimplemented_gainmap_motion_and_animation_are_incompatible() {
        use FeatureCompat::{Convertible, Incompatible};
        let photo_profile = |codec| OutputProfile::Photo { codec };
        // Gain map / Motion Photo фактически сохраняются только в JPEG.
        for feature in [UltraHdrGainmap, HdrGainmapProxdr, MotionPhoto] {
            assert_eq!(
                compat(feature, &photo_profile(PhotoCodec::Jpeg)),
                Convertible
            );
            for codec in [
                PhotoCodec::Avif,
                PhotoCodec::Jxl,
                PhotoCodec::Heic,
                PhotoCodec::Webp,
                PhotoCodec::Png,
            ] {
                assert_eq!(
                    compat(feature, &photo_profile(codec)),
                    Incompatible,
                    "{feature:?} → {codec:?}"
                );
            }
        }
        // Анимация реализована для GIF/WebP/APNG(PNG), но не для AVIF/JXL/HEIC.
        for codec in [PhotoCodec::Gif, PhotoCodec::Webp, PhotoCodec::Png] {
            assert_eq!(
                compat(AnimatedImage, &photo_profile(codec)),
                Convertible,
                "{codec:?}"
            );
        }
        for codec in [PhotoCodec::Avif, PhotoCodec::Jxl, PhotoCodec::Heic] {
            assert_eq!(
                compat(AnimatedImage, &photo_profile(codec)),
                Incompatible,
                "{codec:?}"
            );
        }
        // Preserve теперь блокирует загрузку (а не пропускает до Unsupported).
        let items = vec![photo("a", vec![AnimatedImage])];
        for codec in [PhotoCodec::Avif, PhotoCodec::Jxl] {
            let plan = resolve_features(&items, &OutputProfile::Photo { codec }, &BTreeMap::new());
            assert!(!plan.allowed, "{codec:?}");
            assert_eq!(plan.blocked_features, vec![AnimatedImage]);
            let mut policies = BTreeMap::new();
            policies.insert(AnimatedImage, FeaturePolicy::Remove);
            let plan = resolve_features(&items, &OutputProfile::Photo { codec }, &policies);
            assert!(plan.allowed, "{codec:?} Remove");
        }
    }

    #[test]
    fn features_video_signals_are_not_counted_for_photo_output() {
        let items = vec![photo("p", vec![]), video("v", vec![Hdr10, Spherical360])];
        let plan = resolve_features(
            &items,
            &OutputProfile::Video {
                encoder: VideoEncoder::SvtAv1,
                container: Container::Mkv,
                bit_depth: BitDepth::Ten,
                audio: AudioCodec::Copy,
            },
            &BTreeMap::new(),
        );
        assert_eq!(plan.total_files, 1);
        let hdr = plan.entries.iter().find(|e| e.feature == Hdr10).unwrap();
        assert_eq!(hdr.present_count, 1);
        assert!(hdr.available);
        assert!(plan.allowed);
        let spherical = plan
            .entries
            .iter()
            .find(|e| e.feature == Spherical360)
            .unwrap();
        assert_eq!(spherical.outcome, FeatureOutcome::Preserved);
    }

    #[test]
    fn features_hdr_requires_ten_bit() {
        let items = vec![video("v", vec![Hdr10])];
        let eight = resolve_features(
            &items,
            &OutputProfile::Video {
                encoder: VideoEncoder::SvtAv1,
                container: Container::Mp4,
                bit_depth: BitDepth::Eight,
                audio: AudioCodec::Copy,
            },
            &BTreeMap::new(),
        );
        assert!(!eight.allowed);
        let ten = resolve_features(
            &items,
            &OutputProfile::Video {
                encoder: VideoEncoder::SvtAv1,
                container: Container::Mp4,
                bit_depth: BitDepth::Ten,
                audio: AudioCodec::Copy,
            },
            &BTreeMap::new(),
        );
        assert!(ten.allowed);
    }

    #[test]
    fn features_hdr10_plus_and_dolby_vision_are_explicitly_incompatible() {
        for feature in [Hdr10Plus, DolbyVision] {
            assert_eq!(
                compat(
                    feature,
                    &OutputProfile::Video {
                        encoder: VideoEncoder::SvtAv1,
                        container: Container::Mkv,
                        bit_depth: BitDepth::Ten,
                        audio: AudioCodec::Copy,
                    }
                ),
                FeatureCompat::Incompatible
            );
        }
    }

    #[test]
    fn features_unsupported_feature_absent_does_not_block() {
        let items = vec![photo("a", vec![])];
        let plan = resolve_features(
            &items,
            &OutputProfile::Photo {
                codec: PhotoCodec::Webp,
            },
            &BTreeMap::new(),
        );
        assert!(plan.allowed);
        assert!(
            plan.entries
                .iter()
                .all(|e| e.outcome == FeatureOutcome::NotPresent)
        );
    }
}
