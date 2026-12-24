//! Идентификаторы дополнений медиа и политики сохранения.

use serde::{Deserialize, Serialize};

use crate::model::{MediaItem, MediaKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureId {
    MotionPhoto,
    UltraHdrGainmap,
    #[serde(rename = "hdr_gainmap_proxdr")]
    HdrGainmapProxdr,
    IccProfile,
    ExifXmp,
    GpsLocation,
    AnimatedImage,
    AlphaChannel,
    Hdr10,
    Hlg,
    Hdr10Plus,
    DolbyVision,
    ColorTagsMastering,
    #[serde(rename = "spherical_360")]
    Spherical360,
    SpatialAudio,
    MultiAudioTracks,
    Subtitles,
    Chapters,
    CoverArt,
}

impl FeatureId {
    pub const ALL: [Self; 19] = [
        Self::MotionPhoto,
        Self::UltraHdrGainmap,
        Self::HdrGainmapProxdr,
        Self::IccProfile,
        Self::ExifXmp,
        Self::GpsLocation,
        Self::AnimatedImage,
        Self::AlphaChannel,
        Self::Hdr10,
        Self::Hlg,
        Self::Hdr10Plus,
        Self::DolbyVision,
        Self::ColorTagsMastering,
        Self::Spherical360,
        Self::SpatialAudio,
        Self::MultiAudioTracks,
        Self::Subtitles,
        Self::Chapters,
        Self::CoverArt,
    ];

    #[must_use]
    pub fn is_photo(self) -> bool {
        matches!(
            self,
            Self::MotionPhoto
                | Self::UltraHdrGainmap
                | Self::HdrGainmapProxdr
                | Self::IccProfile
                | Self::ExifXmp
                | Self::GpsLocation
                | Self::AnimatedImage
                | Self::AlphaChannel
        )
    }

    #[must_use]
    pub fn is_video(self) -> bool {
        !self.is_photo()
    }

    #[must_use]
    pub fn applies_to(self, kind: MediaKind) -> bool {
        match kind {
            MediaKind::Photo => self.is_photo(),
            MediaKind::Video => self.is_video(),
        }
    }

    #[must_use]
    pub fn title_ru(self) -> &'static str {
        match self {
            Self::MotionPhoto => "Live / Motion Photo",
            Self::UltraHdrGainmap => "Ultra HDR (gain map)",
            Self::HdrGainmapProxdr => "ProXDR / HDR gain map",
            Self::IccProfile => "ICC-профиль",
            Self::ExifXmp => "EXIF / XMP",
            Self::GpsLocation => "GPS-геолокация",
            Self::AnimatedImage => "Анимация",
            Self::AlphaChannel => "Прозрачность (альфа)",
            Self::Hdr10 => "HDR10",
            Self::Hlg => "HLG",
            Self::Hdr10Plus => "HDR10+",
            Self::DolbyVision => "Dolby Vision",
            Self::ColorTagsMastering => "Цветовые теги и mastering",
            Self::Spherical360 => "360° / сферические метаданные",
            Self::SpatialAudio => "Пространственный звук",
            Self::MultiAudioTracks => "Несколько аудиодорожек",
            Self::Subtitles => "Субтитры",
            Self::Chapters => "Главы",
            Self::CoverArt => "Обложка",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeaturePolicy {
    #[default]
    Preserve,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureCompat {
    Lossless,
    Convertible,
    Incompatible,
}

impl FeatureCompat {
    #[must_use]
    pub fn is_supported(self) -> bool {
        !matches!(self, Self::Incompatible)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureOutcome {
    /// Дополнения нет в выбранных файлах.
    NotPresent,
    /// Будет сохранено (штатно/с преобразованием).
    Preserved,
    /// Пользователь явно снял сохранение.
    Removed,
    /// Формат не поддерживает, а политика `Preserve` — запуск блокируется.
    Blocked,
}

/// Просит Rust-ядро определить дополнения для списка id (для probe-обвязки).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeRequest {
    pub media_id: String,
    pub kind: MediaKind,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub format: String,
}

/// Проверяет, что `MediaItem.features` не содержит дополнений другого типа медиа.
#[must_use]
pub fn applicable_features(item: &MediaItem) -> Vec<FeatureId> {
    let mut out: Vec<_> = item
        .features
        .iter()
        .copied()
        .filter(|f| f.applies_to(item.kind))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}
