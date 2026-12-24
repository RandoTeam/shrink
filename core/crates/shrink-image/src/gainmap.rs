//! Ultra HDR / ProXDR / gain map: распознавание маркеров XMP и политика сохранения.
//!
//! Детекция байтовая (XMP-сегменты JPEG/PNG/WebP). Полноценное перекодирование
//! gain map через libultrahdr/libavif подключается в шаге 13.1; до этого движок
//! честно блокирует несовместимые выходы и делает passthrough для JPEG→JPEG.

use shrink_core::FeatureId;

/// Найти ASCII-подстроку без учёта регистра (только латиница/цифры/символы).
#[must_use]
pub fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|window| {
        window
            .iter()
            .zip(needle)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    })
}

/// Флаги из XMP-текста: motion-контейнер, Ultra HDR/gain map, ProXDR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XmpMarkers {
    pub motion: bool,
    pub ultra_hdr: bool,
    pub proxdr: bool,
}

/// Сканирует XMP-текст (или весь payload APP1) на маркеры дополнений.
#[must_use]
pub fn scan_xmp_markers(payload: &[u8]) -> XmpMarkers {
    let motion = contains_ascii_ci(payload, b"microvideo")
        || contains_ascii_ci(payload, b"motionphoto")
        || contains_ascii_ci(payload, b"gcamera:microvideooffset")
        || contains_ascii_ci(payload, b"container:directory");
    let ultra_hdr = contains_ascii_ci(payload, b"hdrgm")
        || contains_ascii_ci(payload, b"hdr-gain-map")
        || contains_ascii_ci(payload, b"hdrgainmap")
        || contains_ascii_ci(payload, b"hdr_gain_map")
        || contains_ascii_ci(payload, b"urn:iso:std:iso:ts:21496");
    let proxdr = contains_ascii_ci(payload, b"proxdr");
    XmpMarkers {
        motion,
        ultra_hdr,
        proxdr,
    }
}

/// Является ли дополнение gain map / HDR-слоем, требующим специального сохранения.
#[must_use]
pub fn is_gainmap_feature(feature: FeatureId) -> bool {
    matches!(
        feature,
        FeatureId::UltraHdrGainmap | FeatureId::HdrGainmapProxdr
    )
}

/// Является ли дополнение встроенным motion-видео (Live/Motion Photo).
#[must_use]
pub fn is_motion_feature(feature: FeatureId) -> bool {
    feature == FeatureId::MotionPhoto
}

/// Требует ли дополнение побайтового passthrough JPEG→JPEG в текущей реализации
/// (libultrahdr/libavif перекодирование gain map ещё не подключено — шаг 13.1).
#[must_use]
pub fn requires_jpeg_passthrough(feature: FeatureId) -> bool {
    is_gainmap_feature(feature) || is_motion_feature(feature)
}
