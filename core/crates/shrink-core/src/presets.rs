//! Готовые пресеты фото и видео и их человекочитаемые описания.

use serde::{Deserialize, Serialize};

use crate::model::{
    AudioCodec, AudioSettings, BitDepth, Container, PhotoCodec, PhotoSettings, VideoRate,
    VideoSettings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoPresetId {
    ModernJxl,
    ModernAvif,
    LosslessJxl,
    LegacyWebp,
    LegacyJpeg,
    LegacyPng,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoPresetId {
    FilmArchive,
    Balanced,
    MaxCompression,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetSummary {
    pub id: String,
    pub title: String,
    pub description: String,
}

#[must_use]
pub fn photo_preset(id: PhotoPresetId) -> PhotoSettings {
    let mut s = PhotoSettings::default();
    match id {
        PhotoPresetId::ModernJxl => {
            s.codec = PhotoCodec::Jxl;
            s.quality = 90;
            s.effort = 7;
        }
        PhotoPresetId::ModernAvif => {
            s.codec = PhotoCodec::Avif;
            s.quality = 82;
            s.effort = 6;
        }
        PhotoPresetId::LosslessJxl => {
            s.codec = PhotoCodec::Jxl;
            s.lossless = true;
            s.quality = 100;
            s.effort = 7;
        }
        PhotoPresetId::LegacyWebp => {
            s.codec = PhotoCodec::Webp;
            s.quality = 85;
            s.effort = 4;
        }
        PhotoPresetId::LegacyJpeg => {
            s.codec = PhotoCodec::Jpeg;
            s.quality = 88;
            s.effort = 4;
        }
        PhotoPresetId::LegacyPng => {
            s.codec = PhotoCodec::Png;
            s.lossless = true;
            s.quality = 100;
            s.effort = 6;
        }
    }
    s
}

#[must_use]
pub fn video_preset(id: VideoPresetId) -> VideoSettings {
    let mut s = VideoSettings::default();
    match id {
        VideoPresetId::FilmArchive => {
            s.container = Container::Mp4;
            s.rate = VideoRate::Crf { crf: 24 };
            s.preset = 5;
            s.bit_depth = BitDepth::Ten;
            s.film_grain = 12;
            s.film_grain_denoise = false;
            s.denoise = 1;
            s.sharpen = 1;
            s.deband = true;
            s.audio = AudioSettings {
                codec: AudioCodec::Copy,
                ..AudioSettings::default()
            };
        }
        VideoPresetId::Balanced => {
            s.container = Container::Mp4;
            s.rate = VideoRate::Crf { crf: 28 };
            s.preset = 6;
            s.bit_depth = BitDepth::Ten;
            s.film_grain = 8;
            s.denoise = 1;
            s.sharpen = 1;
            s.deband = false;
            s.audio = AudioSettings::default();
        }
        VideoPresetId::MaxCompression => {
            s.container = Container::Mkv;
            s.rate = VideoRate::Crf { crf: 34 };
            s.preset = 7;
            s.bit_depth = BitDepth::Ten;
            s.film_grain = 6;
            s.denoise = 2;
            s.sharpen = 1;
            s.deband = true;
            s.audio = AudioSettings::default();
        }
        VideoPresetId::Custom => {}
    }
    s
}

#[must_use]
pub fn list_photo_presets() -> Vec<PresetSummary> {
    vec![
        PresetSummary {
            id: "modern_jxl".to_owned(),
            title: "JPEG XL — современный баланс".to_owned(),
            description: "Лучшее сжатие без видимой потери; поддерживает HDR и lossless-режим."
                .to_owned(),
        },
        PresetSummary {
            id: "modern_avif".to_owned(),
            title: "AVIF — максимальная совместимость".to_owned(),
            description: "Современный AV1-формат для фото, хорошая поддержка браузерами и Android."
                .to_owned(),
        },
        PresetSummary {
            id: "lossless_jxl".to_owned(),
            title: "JPEG XL lossless".to_owned(),
            description: "Математически точное сжатие без потерь.".to_owned(),
        },
        PresetSummary {
            id: "legacy_webp".to_owned(),
            title: "WebP".to_owned(),
            description: "Старый, но широко поддерживаемый формат с хорошим сжатием.".to_owned(),
        },
        PresetSummary {
            id: "legacy_jpeg".to_owned(),
            title: "JPEG".to_owned(),
            description: "Максимальная совместимость со старыми устройствами.".to_owned(),
        },
        PresetSummary {
            id: "legacy_png".to_owned(),
            title: "PNG lossless".to_owned(),
            description: "Без потерь, поддержка прозрачности и 16-бит.".to_owned(),
        },
    ]
}

#[must_use]
pub fn list_video_presets() -> Vec<PresetSummary> {
    vec![
        PresetSummary {
            id: "film_archive".to_owned(),
            title: "Плёночный архив".to_owned(),
            description: "AV1 10-бит, синтез плёночного зерна, лёгкий денойз/deband/резкость, MP4, аудио copy.".to_owned(),
        },
        PresetSummary {
            id: "balanced".to_owned(),
            title: "Баланс".to_owned(),
            description: "AV1 10-бит CRF 28, умеренное зерно и резкость, MP4.".to_owned(),
        },
        PresetSummary {
            id: "max_compression".to_owned(),
            title: "Максимум сжатия".to_owned(),
            description: "AV1 10-бит CRF 34, усиленный денойз, MKV, аудио copy.".to_owned(),
        },
        PresetSummary {
            id: "custom".to_owned(),
            title: "Пользовательский".to_owned(),
            description: "Все параметры настраиваются вручную.".to_owned(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BitDepth, VideoEncoder};
    use crate::validation::{validate_photo_settings, validate_video_settings};

    #[test]
    fn every_preset_is_valid() {
        for p in [
            PhotoPresetId::ModernJxl,
            PhotoPresetId::ModernAvif,
            PhotoPresetId::LosslessJxl,
            PhotoPresetId::LegacyWebp,
            PhotoPresetId::LegacyJpeg,
            PhotoPresetId::LegacyPng,
        ] {
            validate_photo_settings(&photo_preset(p)).unwrap();
        }
        for p in [
            VideoPresetId::FilmArchive,
            VideoPresetId::Balanced,
            VideoPresetId::MaxCompression,
            VideoPresetId::Custom,
        ] {
            validate_video_settings(&video_preset(p)).unwrap();
        }
    }

    #[test]
    fn film_archive_has_grain_and_ten_bit() {
        let s = video_preset(VideoPresetId::FilmArchive);
        assert_eq!(s.bit_depth, BitDepth::Ten);
        assert!(s.film_grain > 0);
        assert!(s.deband);
        assert_eq!(s.encoder, VideoEncoder::SvtAv1);
    }
}
