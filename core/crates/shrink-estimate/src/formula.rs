//! Формулы прогноза размера.

use serde::{Deserialize, Serialize};
use shrink_core::model::VideoRate;
use shrink_core::model::{BitDepth, MediaItem, PhotoCodec, PhotoSettings, Resize, VideoSettings};

use crate::calibration::Calibration;

pub const AUDIO_COPY_ASSUMED_KBPS: u32 = 128;
pub const CONTAINER_OVERHEAD_RATIO: f64 = 0.015;
pub const CONTAINER_FIXED_BYTES: u64 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstimateMethod {
    TargetBitrateFormula,
    CrfModel,
    PhotoModel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeEstimate {
    pub media_id: String,
    pub low_bytes: u64,
    pub expected_bytes: u64,
    pub high_bytes: u64,
    pub method: EstimateMethod,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionEstimate {
    pub items: Vec<SizeEstimate>,
    pub total_low_bytes: u64,
    pub total_expected_bytes: u64,
    pub total_high_bytes: u64,
}

fn clamp_estimate(expected: f64, low_ratio: f64, high_ratio: f64) -> (u64, u64, u64) {
    let expected = expected.max(0.0);
    let expected_bytes = expected.round() as u64;
    let low_bytes = (expected * low_ratio).floor().max(0.0) as u64;
    let high_bytes = (expected * high_ratio).ceil().max(0.0) as u64;
    (
        low_bytes.min(expected_bytes),
        expected_bytes,
        high_bytes.max(expected_bytes),
    )
}

fn resize_pixels_factor(item: &MediaItem, resize: &Resize) -> f64 {
    if resize.is_keep() || item.width == 0 || item.height == 0 {
        return 1.0;
    }
    let src_w = f64::from(item.width);
    let src_h = f64::from(item.height);
    let (dst_w, dst_h) = match (resize.width, resize.height) {
        (Some(w), Some(h)) => (f64::from(w), f64::from(h)),
        (Some(w), None) => (f64::from(w), f64::from(w) * src_h / src_w),
        (None, Some(h)) => (f64::from(h) * src_w / src_h, f64::from(h)),
        (None, None) => (src_w, src_h),
    };
    let ratio = (dst_w * dst_h) / (src_w * src_h);
    ratio.clamp(0.0, 16.0).powf(0.9)
}

/// Точная формула для target-bitrate: `(video_kbps + audio_kbps) * длительность / 8`
/// плюс оверхед контейнера. Диапазон ±3% отражает округление/заголовки.
#[must_use]
pub fn target_bitrate_bytes(video_kbps: u32, audio_kbps: u32, duration_ms: u64) -> (u64, u64, u64) {
    let duration_s = duration_ms as f64 / 1000.0;
    let payload_bits = duration_s * f64::from(video_kbps + audio_kbps) * 1000.0;
    let payload_bytes = payload_bits / 8.0;
    let total = payload_bytes.mul_add(1.0 + CONTAINER_OVERHEAD_RATIO, CONTAINER_FIXED_BYTES as f64);
    let expected = total.round() as u64;
    // Границы округляются внутрь/наружу так, чтобы отклонение гарантированно было ≤ ±3%.
    let low = (expected * 97).div_ceil(100);
    let high = expected * 103 / 100;
    (low.min(expected), expected, high.max(expected))
}

fn photo_codec_key(codec: PhotoCodec) -> &'static str {
    match codec {
        PhotoCodec::Jxl => "jxl",
        PhotoCodec::Avif => "avif",
        PhotoCodec::Webp => "webp",
        PhotoCodec::Heic => "heic",
        PhotoCodec::Jpeg => "jpeg",
        PhotoCodec::Png => "png",
        PhotoCodec::Gif => "gif",
        PhotoCodec::Bmp => "bmp",
        PhotoCodec::Tiff => "tiff",
    }
}

#[must_use]
pub fn estimate_video(item: &MediaItem, settings: &VideoSettings) -> SizeEstimate {
    estimate_video_with_calibration(item, settings, &Calibration::default())
}

/// Прогноз видео с применением калибровки (`crf_base_ratio` и поправки `crf:N`).
#[must_use]
pub fn estimate_video_with_calibration(
    item: &MediaItem,
    settings: &VideoSettings,
    calibration: &Calibration,
) -> SizeEstimate {
    if let VideoRate::TargetBitrate { kbps } = settings.rate {
        let audio_kbps = match settings.audio.codec {
            shrink_core::AudioCodec::Copy => AUDIO_COPY_ASSUMED_KBPS,
            _ => settings.audio.bitrate_kbps,
        };
        let (low, expected, high) = target_bitrate_bytes(kbps, audio_kbps, item.duration_ms);
        return SizeEstimate {
            media_id: item.id.clone(),
            low_bytes: low,
            expected_bytes: expected,
            high_bytes: high,
            method: EstimateMethod::TargetBitrateFormula,
        };
    }
    let VideoRate::Crf { crf } = settings.rate else {
        unreachable!("rate is either target bitrate or crf");
    };
    // База: AV1 CRF 28 обычно даёт ~0.55 от размера типичного исходника;
    // коэффициент и поправка по CRF берутся из калибровки (по умолчанию 0.55/1.0).
    let crf_factor = 2.0_f64.powf((28.0 - f64::from(crf)) / 6.0);
    let grain_factor = 1.0 + f64::from(settings.film_grain) * 0.008;
    let denoise_factor = (1.0 - f64::from(settings.denoise) * 0.05).max(0.5);
    let sharpen_factor = 1.0 + f64::from(settings.sharpen) * 0.03;
    let bit_depth_factor = if settings.bit_depth == BitDepth::Ten {
        1.03
    } else {
        1.0
    };
    let preset_factor = 1.0 + (f64::from(settings.preset) - 6.0).clamp(-6.0, 7.0) * 0.01;
    let resize_factor = resize_pixels_factor(item, &settings.resize);
    let correction = calibration
        .video_corrections
        .get(&format!("crf:{crf}"))
        .copied()
        .unwrap_or(1.0);
    let expected = (item.size_bytes as f64)
        * calibration.crf_base_ratio
        * crf_factor
        * grain_factor
        * denoise_factor
        * sharpen_factor
        * bit_depth_factor
        * preset_factor
        * resize_factor
        * correction;
    // Не даём эвристике обещать рост больше исходника: верхняя граница ограничена разумным.
    let expected = expected.min(item.size_bytes as f64 * 1.25).max(1024.0);
    let (low, expected_bytes, high) = clamp_estimate(expected, 0.70, 1.35);
    SizeEstimate {
        media_id: item.id.clone(),
        low_bytes: low,
        expected_bytes,
        high_bytes: high,
        method: EstimateMethod::CrfModel,
    }
}

#[must_use]
pub fn photo_ratio(settings: &PhotoSettings) -> f64 {
    let q = f64::from(settings.quality);
    let lossy_base = match settings.codec {
        PhotoCodec::Jxl => 0.10 + 0.0033 * q,
        PhotoCodec::Avif => 0.08 + 0.0035 * q,
        PhotoCodec::Webp => 0.20 + 0.005 * q,
        PhotoCodec::Heic => 0.15 + 0.004 * q,
        PhotoCodec::Jpeg => 0.25 + 0.005 * q,
        PhotoCodec::Png => 1.80,
        PhotoCodec::Gif => 0.75,
        PhotoCodec::Bmp => 3.00,
        PhotoCodec::Tiff => 2.00,
    };
    let ratio = if settings.lossless {
        match settings.codec {
            PhotoCodec::Jxl => 0.82,
            PhotoCodec::Avif => 0.65,
            PhotoCodec::Webp => 0.85,
            PhotoCodec::Png => 1.90,
            PhotoCodec::Tiff => 2.20,
            PhotoCodec::Bmp => 3.00,
            PhotoCodec::Gif => 0.80,
            PhotoCodec::Heic | PhotoCodec::Jpeg => lossy_base,
        }
    } else {
        lossy_base
    };
    ratio.clamp(0.05, 5.0)
}

#[must_use]
pub fn estimate_photo(item: &MediaItem, settings: &PhotoSettings) -> SizeEstimate {
    estimate_photo_with_calibration(item, settings, &Calibration::default())
}

/// Прогноз фото с применением калибровки (`photo_multiplier` × множитель кодека).
#[must_use]
pub fn estimate_photo_with_calibration(
    item: &MediaItem,
    settings: &PhotoSettings,
    calibration: &Calibration,
) -> SizeEstimate {
    let key = photo_codec_key(settings.codec);
    let base_ratio = photo_ratio(settings) * resize_pixels_factor(item, &settings.resize);
    let base_expected = (item.size_bytes as f64 * base_ratio).max(512.0);
    let factor = calibration.photo_multiplier * calibration.photo_codec_multiplier(key);
    let expected = (base_expected * factor).max(512.0);
    let (default_low, expected_bytes, default_high) = clamp_estimate(expected, 0.65, 1.50);
    // Если кодек откалиброван с наблюдаемым разбросом, диапазон честно расширяется
    // до фактически измеренных границ отношения факт/база.
    let (low_bytes, high_bytes) =
        if let Some((low_ratio, high_ratio)) = calibration.photo_codec_range(key) {
            let low = (base_expected * calibration.photo_multiplier * low_ratio).floor() as u64;
            let high = (base_expected * calibration.photo_multiplier * high_ratio).ceil() as u64;
            (
                low.min(expected_bytes),
                default_high.max(high).max(expected_bytes),
            )
        } else {
            (default_low, default_high)
        };
    SizeEstimate {
        media_id: item.id.clone(),
        low_bytes,
        expected_bytes,
        high_bytes,
        method: EstimateMethod::PhotoModel,
    }
}

fn sum_estimates(items: Vec<SizeEstimate>) -> SelectionEstimate {
    let mut low = 0u64;
    let mut expected = 0u64;
    let mut high = 0u64;
    for item in &items {
        low = low.saturating_add(item.low_bytes);
        expected = expected.saturating_add(item.expected_bytes);
        high = high.saturating_add(item.high_bytes);
    }
    SelectionEstimate {
        items,
        total_low_bytes: low,
        total_expected_bytes: expected,
        total_high_bytes: high,
    }
}

#[must_use]
pub fn estimate_selection_video(
    items: &[MediaItem],
    settings: &VideoSettings,
) -> SelectionEstimate {
    estimate_selection_video_with_calibration(items, settings, &Calibration::default())
}

/// Прогноз выбранных видео с переданной калибровкой (шаг G5.3).
#[must_use]
pub fn estimate_selection_video_with_calibration(
    items: &[MediaItem],
    settings: &VideoSettings,
    calibration: &Calibration,
) -> SelectionEstimate {
    let estimates = items
        .iter()
        .filter(|i| i.kind == shrink_core::MediaKind::Video)
        .map(|i| estimate_video_with_calibration(i, settings, calibration))
        .collect();
    sum_estimates(estimates)
}

#[must_use]
pub fn estimate_selection_photo(
    items: &[MediaItem],
    settings: &PhotoSettings,
) -> SelectionEstimate {
    estimate_selection_photo_with_calibration(items, settings, &Calibration::default())
}

/// Прогноз выбранных фото с переданной калибровкой (шаг G5.3).
#[must_use]
pub fn estimate_selection_photo_with_calibration(
    items: &[MediaItem],
    settings: &PhotoSettings,
    calibration: &Calibration,
) -> SelectionEstimate {
    let estimates = items
        .iter()
        .filter(|i| i.kind == shrink_core::MediaKind::Photo)
        .map(|i| estimate_photo_with_calibration(i, settings, calibration))
        .collect();
    sum_estimates(estimates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::model::{AudioCodec, AudioSettings, Container, MediaKind, VideoEncoder};

    fn item(kind: MediaKind, size: u64, w: u32, h: u32, duration_ms: u64) -> MediaItem {
        MediaItem {
            id: "x".to_owned(),
            uri: String::new(),
            kind,
            display_name: "x".to_owned(),
            folder: "Pictures".to_owned(),
            bucket: "Pictures".to_owned(),
            capture_date_ms: 0,
            date_added_ms: 0,
            size_bytes: size,
            width: w,
            height: h,
            duration_ms,
            mime: String::new(),
            format: String::new(),
            root_folder: None,
            companion_uris: Vec::new(),
            features: Vec::new(),
        }
    }

    #[test]
    fn target_bitrate_formula_matches_hand_calculation() {
        // 60 c, 1000 kbps видео + 128 kbps аудио = 1128 kbps -> 8 460 000 байт
        // * 1.015 + 4096 = 8 590 996 байт.
        let (low, expected, high) = target_bitrate_bytes(1000, 128, 60_000);
        assert_eq!(expected, 8_590_996);
        assert!(low <= expected && expected <= high);
        // Формула гарантирует ±3% (границы округлены внутрь).
        assert!((expected - low) * 100 <= expected * 3);
        assert!((high - expected) * 100 <= expected * 3);
    }

    #[test]
    fn target_bitrate_video_uses_audio_settings() {
        let s = VideoSettings {
            rate: VideoRate::TargetBitrate { kbps: 2000 },
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 96,
            },
            ..VideoSettings::default()
        };
        let est = estimate_video(&item(MediaKind::Video, 1_000_000, 1920, 1080, 10_000), &s);
        let (_, expected, _) = target_bitrate_bytes(2000, 96, 10_000);
        assert_eq!(est.expected_bytes, expected);
        assert_eq!(est.method, EstimateMethod::TargetBitrateFormula);
    }

    #[test]
    fn crf_monotonic_and_grain_increases_size() {
        let media = item(MediaKind::Video, 100_000_000, 1920, 1080, 60_000);
        let low = estimate_video(
            &media,
            &VideoSettings {
                rate: VideoRate::Crf { crf: 22 },
                ..VideoSettings::default()
            },
        );
        let high = estimate_video(
            &media,
            &VideoSettings {
                rate: VideoRate::Crf { crf: 34 },
                ..VideoSettings::default()
            },
        );
        assert!(high.expected_bytes < low.expected_bytes);
        let grainy = estimate_video(
            &media,
            &VideoSettings {
                rate: VideoRate::Crf { crf: 28 },
                film_grain: 30,
                ..VideoSettings::default()
            },
        );
        let plain = estimate_video(
            &media,
            &VideoSettings {
                rate: VideoRate::Crf { crf: 28 },
                ..VideoSettings::default()
            },
        );
        assert!(grainy.expected_bytes > plain.expected_bytes);
        assert!(
            plain.low_bytes <= plain.expected_bytes && plain.expected_bytes <= plain.high_bytes
        );
    }

    #[test]
    fn photo_quality_and_resize_change_estimate() {
        let media = item(MediaKind::Photo, 5_000_000, 4000, 3000, 0);
        let high_q = estimate_photo(
            &media,
            &PhotoSettings {
                codec: PhotoCodec::Jxl,
                quality: 95,
                ..PhotoSettings::default()
            },
        );
        let low_q = estimate_photo(
            &media,
            &PhotoSettings {
                codec: PhotoCodec::Jxl,
                quality: 60,
                ..PhotoSettings::default()
            },
        );
        assert!(high_q.expected_bytes > low_q.expected_bytes);
        let resized = estimate_photo(
            &media,
            &PhotoSettings {
                resize: Resize {
                    width: Some(2000),
                    height: Some(1500),
                },
                ..PhotoSettings::default()
            },
        );
        let full = estimate_photo(&media, &PhotoSettings::default());
        assert!(resized.expected_bytes < full.expected_bytes);
        assert!(
            resized.low_bytes <= resized.expected_bytes
                && resized.expected_bytes <= resized.high_bytes
        );
    }

    #[test]
    fn selection_sums_only_matching_kind() {
        let items = vec![
            item(MediaKind::Photo, 1_000_000, 100, 100, 0),
            item(MediaKind::Photo, 2_000_000, 100, 100, 0),
            item(MediaKind::Video, 9_000_000, 100, 100, 1000),
        ];
        let est = estimate_selection_photo(&items, &PhotoSettings::default());
        assert_eq!(est.items.len(), 2);
        assert_eq!(
            est.total_high_bytes,
            est.items.iter().map(|e| e.high_bytes).sum::<u64>()
        );
        assert_eq!(
            est.total_low_bytes,
            est.items.iter().map(|e| e.low_bytes).sum::<u64>()
        );
    }

    #[test]
    fn crf_estimate_capped_and_nonzero_for_tiny_source() {
        let media = item(MediaKind::Video, 0, 1920, 1080, 1000);
        let est = estimate_video(&media, &VideoSettings::default());
        assert!(est.low_bytes >= 716);
        assert!(est.expected_bytes >= 1024);
        let media = item(MediaKind::Video, 10_000_000, 1920, 1080, 1000);
        let est = estimate_video(
            &media,
            &VideoSettings {
                rate: VideoRate::Crf { crf: 0 },
                ..VideoSettings::default()
            },
        );
        assert!(est.expected_bytes <= 12_500_000);
    }

    #[test]
    fn container_and_encoder_do_not_break_estimate() {
        let s = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            container: Container::Webm,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 96,
            },
            ..VideoSettings::default()
        };
        let est = estimate_video(&item(MediaKind::Video, 10_000_000, 1920, 1080, 10_000), &s);
        assert!(est.expected_bytes > 0);
    }
}
