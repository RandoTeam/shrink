//! Сохранение/удаление метаданных JPEG (ICC/EXIF/XMP/APP13) при конвертации.
//!
//! FFmpeg-путь при перекодировании JPEG теряет EXIF/XMP и не удаляет ICC по
//! `-map_metadata -1`; поэтому после успешной конвертации JPEG→JPEG движок
//! пересаживает разрешённые APP-сегменты из исходника в результат (или вырезает
//! их при явном `Remove`/strip). Для Ultra HDR JPEG результат libultrahdr уже
//! содержит собственные XMP/MPF/ICC gain map — они сохраняются отдельно от
//! переносимых пользовательских метаданных.

use std::collections::BTreeSet;

use shrink_core::{FeatureId, FeatureOutcome, FeaturePlan};

use crate::ImageError;
use crate::features::{exif_has_gps, jpeg_app_segments, strip_exif_gps};
use crate::gainmap::{XmpMarkers, contains_ascii_ci, scan_xmp_markers};

#[derive(Debug, Clone, Copy, Default)]
pub struct JpegMetadataKeep {
    pub exif_xmp: bool,
    pub icc: bool,
    pub gps: bool,
}

impl JpegMetadataKeep {
    /// Какие метаданные сохранять по `FeaturePlan` (только `Preserved`).
    #[must_use]
    pub fn from_plan(plan: &FeaturePlan) -> Self {
        let preserved = |feature: FeatureId| {
            plan.entries
                .iter()
                .any(|e| e.feature == feature && e.outcome == FeatureOutcome::Preserved)
        };
        Self {
            exif_xmp: preserved(FeatureId::ExifXmp),
            icc: preserved(FeatureId::IccProfile),
            gps: preserved(FeatureId::GpsLocation),
        }
    }
}

/// Настройки переноса сегментов исходника в JPEG-результат.
#[derive(Debug, Clone, Copy, Default)]
pub struct JpegSegmentPolicy {
    pub keep: JpegMetadataKeep,
    /// Не переносить исходный XMP gain map (Ultra HDR/ProXDR) — результат
    /// libultrahdr содержит собственный согласованный XMP.
    pub skip_gainmap_xmp: bool,
    /// Не переносить исходный Motion Photo XMP (политика `Remove`).
    pub skip_motion_xmp: bool,
}

fn is_xmp(payload: &[u8]) -> bool {
    contains_ascii_ci(payload, b"xap/1.0") || contains_ascii_ci(payload, b"x:xmpmeta")
}

fn is_metadata_marker(marker: u8) -> bool {
    matches!(marker, 0xE1..=0xED | 0xEF | 0xFE)
}

/// Собирает APP-сегменты исходника, которые нужно перенести в JPEG-результат.
#[must_use]
pub fn select_jpeg_segments(source: &[u8], policy: JpegSegmentPolicy) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    for (marker, payload) in jpeg_app_segments(source) {
        match marker {
            0xE1 => {
                if payload.starts_with(b"Exif\0\0") {
                    let has_gps = exif_has_gps(&payload);
                    let should_take = policy.keep.exif_xmp || (policy.keep.gps && has_gps);
                    if should_take {
                        if has_gps && !policy.keep.gps {
                            if let Some(stripped) = strip_exif_gps(&payload) {
                                out.push((marker, stripped));
                            }
                        } else {
                            out.push((marker, payload));
                        }
                    }
                } else if is_xmp(&payload) {
                    let markers: XmpMarkers = scan_xmp_markers(&payload);
                    let skip_gainmap = policy.skip_gainmap_xmp
                        && (markers.ultra_hdr
                            || markers.proxdr
                            || contains_ascii_ci(&payload, b"hdrgainmap"));
                    let skip_motion = policy.skip_motion_xmp && markers.motion;
                    if policy.keep.exif_xmp && !skip_gainmap && !skip_motion {
                        out.push((marker, payload));
                    }
                }
            }
            0xE2 => {
                if payload.starts_with(b"ICC_PROFILE\0") && policy.keep.icc {
                    out.push((marker, payload));
                }
            }
            0xED | 0xFE if policy.keep.exif_xmp => {
                out.push((marker, payload));
            }
            _ => {}
        }
    }
    out
}

/// Что сохранять из собственных метаданных выходного JPEG (например, Ultra HDR).
#[derive(Debug, Clone, Copy, Default)]
pub struct RewriteOutputKeep {
    /// Сохранить APP2 MPF (индекс secondary image для gain map/Motion Photo).
    pub mpf: bool,
    /// Сохранить XMP с маркерами gain map, сгенерированный libultrahdr.
    pub gainmap_xmp: bool,
    /// Сохранить ICC-профиль, сгенерированный libultrahdr (если исходный ICC
    /// не переносится и не удаляется).
    pub icc: bool,
}

/// Пересобирает JPEG: убирает метаданные APP-сегменты из `output` (кроме
/// разрешённых `keep_output`) и вставляет `segments` после SOI/APP0.
#[must_use]
pub fn rewrite_jpeg_metadata(
    output: &[u8],
    segments: &[(u8, Vec<u8>)],
    keep_output: RewriteOutputKeep,
) -> Vec<u8> {
    if output.len() < 4 || output[0] != 0xFF || output[1] != 0xD8 {
        return output.to_vec();
    }
    let mut body = Vec::with_capacity(output.len() + 256);
    body.extend_from_slice(&output[0..2]);
    let mut i = 2usize;
    // APP0 (JFIF) оставляем первым, source-сегменты вставляем после него.
    if output.len() >= 6 && output[2] == 0xFF && output[3] == 0xE0 {
        let len = usize::from(u16::from_be_bytes([output[4], output[5]]));
        let end = 4usize.saturating_add(len);
        if len >= 2 && end <= output.len() {
            body.extend_from_slice(&output[2..end]);
            i = end;
        }
    }
    for (marker, payload) in segments {
        let len = payload.len().saturating_add(2);
        if let Ok(len_u16) = u16::try_from(len) {
            body.push(0xFF);
            body.push(*marker);
            body.extend_from_slice(&len_u16.to_be_bytes());
            body.extend_from_slice(payload);
        }
    }
    let mut tail_start = output.len();
    while i + 4 <= output.len() {
        if output[i] != 0xFF {
            tail_start = i;
            break;
        }
        let mut j = i + 1;
        while j < output.len() && output[j] == 0xFF {
            j += 1;
        }
        if j >= output.len() {
            tail_start = i;
            break;
        }
        let marker = output[j];
        if marker == 0xDA || marker == 0xD9 {
            tail_start = i;
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            body.extend_from_slice(&output[i..=j]);
            i = j + 1;
            continue;
        }
        let seg_start = j + 1;
        if seg_start + 2 > output.len() {
            tail_start = i;
            break;
        }
        let len = usize::from(u16::from_be_bytes([
            output[seg_start],
            output[seg_start + 1],
        ]));
        if len < 2 || seg_start + len > output.len() {
            tail_start = i;
            break;
        }
        let seg_end = seg_start + len;
        let payload = &output[seg_start + 2..seg_end];
        let keep = if !is_metadata_marker(marker) {
            true
        } else if marker == 0xE2 && payload.starts_with(b"MPF\0") {
            keep_output.mpf
        } else if marker == 0xE2 && payload.starts_with(b"ICC_PROFILE\0") {
            keep_output.icc
        } else if marker == 0xE1 && is_xmp(payload) {
            let markers = scan_xmp_markers(payload);
            keep_output.gainmap_xmp && (markers.ultra_hdr || markers.proxdr)
        } else {
            false
        };
        if keep {
            body.extend_from_slice(&output[i..seg_end]);
        }
        i = seg_end;
    }
    if tail_start > i {
        body.extend_from_slice(&output[i..tail_start]);
    }
    body.extend_from_slice(&output[tail_start..]);
    body
}

/// Проверяет post-probe: все Preserved-дополнения присутствуют в результате,
/// а Removed — отсутствуют. Возвращает типизированную ошибку проверки.
pub fn verify_feature_plan(
    plan: &FeaturePlan,
    output_features: &BTreeSet<FeatureId>,
) -> Result<(), ImageError> {
    for entry in &plan.entries {
        match entry.outcome {
            FeatureOutcome::Preserved if !output_features.contains(&entry.feature) => {
                return Err(ImageError::FeatureVerification(format!(
                    "дополнение «{}» помечено Preserve, но post-probe не нашёл его в результате ({:?})",
                    entry.title, entry.feature
                )));
            }
            FeatureOutcome::Removed if output_features.contains(&entry.feature) => {
                return Err(ImageError::FeatureVerification(format!(
                    "дополнение «{}» помечено Remove, но post-probe всё ещё видит его в результате ({:?})",
                    entry.title, entry.feature
                )));
            }
            _ => {}
        }
    }
    Ok(())
}
