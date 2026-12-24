//! Доменная модель медиа, настроек конвертации и профилей вывода.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Версия JSON-контракта между Rust-ядром и Kotlin/CLI.
pub const FFI_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Photo,
    Video,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: String,
    #[serde(default)]
    pub uri: String,
    pub kind: MediaKind,
    #[serde(default)]
    pub display_name: String,
    /// Полный путь папки без завершающего `/`, например `Pictures/1`.
    #[serde(default)]
    pub folder: String,
    /// Имя непосредственной папки (bucket), например `1`.
    #[serde(default)]
    pub bucket: String,
    #[serde(default)]
    pub capture_date_ms: i64,
    #[serde(default)]
    pub date_added_ms: i64,
    pub size_bytes: u64,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub mime: String,
    /// Нормализованное расширение/формат в нижнем регистре: `jpg`, `png`, `mp4`, `hevc`.
    #[serde(default)]
    pub format: String,
    /// Корень выбора (папка, выбранная пользователем целиком), если известен.
    #[serde(default)]
    pub root_folder: Option<String>,
    /// Связанные файлы-компаньоны (например, MOV у парного Live Photo).
    #[serde(default)]
    pub companion_uris: Vec<String>,
    /// Обнаруженные дополнения (заполняются probe-индексом/кэшем).
    #[serde(default)]
    pub features: Vec<crate::features::FeatureId>,
}

impl MediaItem {
    /// Дата для фильтрации: съёмка, иначе дата добавления.
    #[must_use]
    pub fn effective_date_ms(&self) -> i64 {
        if self.capture_date_ms > 0 {
            self.capture_date_ms
        } else {
            self.date_added_ms
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoCodec {
    Jxl,
    Avif,
    Webp,
    Heic,
    Jpeg,
    Png,
    Gif,
    Bmp,
    Tiff,
}

impl PhotoCodec {
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jxl => "jxl",
            Self::Avif => "avif",
            Self::Webp => "webp",
            Self::Heic => "heic",
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }

    #[must_use]
    pub fn is_modern(self) -> bool {
        matches!(self, Self::Jxl | Self::Avif)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoEncoder {
    SvtAv1,
    AomAv1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
}

impl Container {
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCodec {
    Copy,
    Opus,
    Aac,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BitDepth {
    Eight,
    Ten,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Resize {
    /// `None` = сохранить исходную ширину/высоту соответствующей стороны.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

impl Resize {
    #[must_use]
    pub fn is_keep(&self) -> bool {
        self.width.is_none() && self.height.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoSettings {
    pub codec: PhotoCodec,
    #[serde(default)]
    pub lossless: bool,
    /// 1..=100; для JXL преобразуется в Butteraugli distance, для AVIF — в CRF.
    #[serde(default = "default_quality")]
    pub quality: u8,
    /// 1..=9 (усилие кодека).
    #[serde(default = "default_effort")]
    pub effort: u8,
    /// Предпочитать 4:4:4 для кодека (если поддерживается).
    #[serde(default)]
    pub chroma_444: bool,
    #[serde(default)]
    pub resize: Resize,
    /// Явно удалить GPS-метаданные.
    #[serde(default)]
    pub strip_gps: bool,
    /// Удалить все метаданные (EXIF/XMP/ICC) — эквивалент `Remove` для метаданных.
    #[serde(default)]
    pub strip_metadata: bool,
    #[serde(default)]
    pub feature_policies: BTreeMap<crate::features::FeatureId, crate::features::FeaturePolicy>,
}

fn default_quality() -> u8 {
    90
}

fn default_effort() -> u8 {
    7
}

impl Default for PhotoSettings {
    fn default() -> Self {
        Self {
            codec: PhotoCodec::Jxl,
            lossless: false,
            quality: default_quality(),
            effort: default_effort(),
            chroma_444: false,
            resize: Resize::default(),
            strip_gps: false,
            strip_metadata: false,
            feature_policies: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoRate {
    Crf { crf: u8 },
    TargetBitrate { kbps: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSettings {
    pub codec: AudioCodec,
    #[serde(default = "default_audio_bitrate")]
    pub bitrate_kbps: u32,
}

fn default_audio_bitrate() -> u32 {
    128
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            codec: AudioCodec::Copy,
            bitrate_kbps: default_audio_bitrate(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSettings {
    pub encoder: VideoEncoder,
    pub container: Container,
    pub rate: VideoRate,
    /// Пресет SVT-AV1 (0..=13) или cpu-used для libaom (0..=8); валидация зависит от энкодера.
    #[serde(default = "default_video_preset")]
    pub preset: u8,
    #[serde(default = "default_bit_depth")]
    pub bit_depth: BitDepth,
    /// Сила синтеза зерна (film grain), 0 = выключено.
    #[serde(default)]
    pub film_grain: u8,
    /// Денойзить перед синтезом зерна (SVT-AV1 `film-grain-denoise`).
    #[serde(default)]
    pub film_grain_denoise: bool,
    /// Сила входного денойза: 0 выкл, 1..=3.
    #[serde(default)]
    pub denoise: u8,
    /// Резкость: 0 выкл, 1..=3.
    #[serde(default)]
    pub sharpen: u8,
    #[serde(default)]
    pub deband: bool,
    #[serde(default)]
    pub resize: Resize,
    #[serde(default)]
    pub audio: AudioSettings,
    #[serde(default)]
    pub feature_policies: BTreeMap<crate::features::FeatureId, crate::features::FeaturePolicy>,
}

fn default_video_preset() -> u8 {
    6
}

fn default_bit_depth() -> BitDepth {
    BitDepth::Ten
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            encoder: VideoEncoder::SvtAv1,
            container: Container::Mp4,
            rate: VideoRate::Crf { crf: 28 },
            preset: default_video_preset(),
            bit_depth: default_bit_depth(),
            film_grain: 0,
            film_grain_denoise: false,
            denoise: 0,
            sharpen: 0,
            deband: false,
            resize: Resize::default(),
            audio: AudioSettings::default(),
            feature_policies: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OutputProfile {
    Photo {
        codec: PhotoCodec,
    },
    Video {
        encoder: VideoEncoder,
        container: Container,
        bit_depth: BitDepth,
        audio: AudioCodec,
    },
}

impl From<&PhotoSettings> for OutputProfile {
    fn from(s: &PhotoSettings) -> Self {
        Self::Photo { codec: s.codec }
    }
}

impl From<&VideoSettings> for OutputProfile {
    fn from(s: &VideoSettings) -> Self {
        Self::Video {
            encoder: s.encoder,
            container: s.container,
            bit_depth: s.bit_depth,
            audio: s.audio.codec,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputLayout {
    #[default]
    MirrorSource,
    Flat,
    ByMediaType,
    CustomRules,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FeatureDetection {
    pub media_id: String,
    #[serde(default)]
    pub features: Vec<crate::features::FeatureId>,
    #[serde(default)]
    pub probe_ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    /// Дополнительные сведения (Motion Photo offset, наличие парного видео и т.п.).
    #[serde(default)]
    pub details: BTreeMap<String, String>,
}
