//! `shrink-core` — доменная модель, пресеты, фильтры, дополнения медиа и матрица совместимости.
//!
//! Крейт не выполняет I/O и не зависит от Android: всё, что можно проверить
//! детерминированно, живёт здесь и покрывается unit/property-тестами.

pub mod compat;
pub mod features;
pub mod model;
pub mod presets;
pub mod quality;
pub mod query;
pub mod validation;

pub use compat::{
    FeatureEntry, FeaturePlan, compat, resolve_features, resolve_photo_features,
    resolve_video_features,
};
pub use features::{
    FeatureCompat, FeatureId, FeatureOutcome, FeaturePolicy, ProbeRequest, applicable_features,
};
pub use model::{
    AudioCodec, AudioSettings, BitDepth, Container, FFI_SCHEMA_VERSION, FeatureDetection,
    MediaItem, MediaKind, OutputLayout, OutputProfile, PhotoCodec, PhotoSettings, Resize,
    VideoEncoder, VideoRate, VideoSettings,
};
pub use quality::{
    PHOTO_QUALITY_CANDIDATES, QualityCandidate, QualityPreset, VIDEO_QUALITY_CANDIDATES,
    VIDEO_QUALITY_PRESETS,
};
pub use query::{SelectionQuery, SelectionStats, aggregate, filter_items};
pub use validation::{ValidationError, validate_photo_settings, validate_video_settings};

/// Семантическая версия ядра (для FFI smoke-теста и экрана «О приложении»).
#[must_use]
pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip_of_settings_and_plan() {
        let settings = presets::video_preset(presets::VideoPresetId::FilmArchive);
        let json = serde_json::to_string(&settings).unwrap();
        let back: VideoSettings = serde_json::from_str(&json).unwrap();
        let json2 = serde_json::to_string(&back).unwrap();
        assert_eq!(json, json2);

        let photo = presets::photo_preset(presets::PhotoPresetId::ModernJxl);
        let json = serde_json::to_string(&photo).unwrap();
        let back: PhotoSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.codec, PhotoCodec::Jxl);
    }

    #[test]
    fn feature_id_serde_names_are_stable() {
        let cases = [
            (FeatureId::MotionPhoto, "\"motion_photo\""),
            (FeatureId::UltraHdrGainmap, "\"ultra_hdr_gainmap\""),
            (FeatureId::HdrGainmapProxdr, "\"hdr_gainmap_proxdr\""),
            (FeatureId::Spherical360, "\"spherical_360\""),
            (FeatureId::Hdr10Plus, "\"hdr10_plus\""),
        ];
        for (id, expected) in cases {
            assert_eq!(serde_json::to_string(&id).unwrap(), expected);
        }
    }

    #[test]
    fn schema_version_is_one() {
        assert_eq!(FFI_SCHEMA_VERSION, 1);
        assert_ne!(core_version(), "");
    }
}
