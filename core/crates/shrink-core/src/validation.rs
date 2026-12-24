//! Валидация настроек фото и видео.

use thiserror::Error;

use crate::model::{
    AudioCodec, BitDepth, Container, PhotoCodec, PhotoSettings, VideoEncoder, VideoRate,
    VideoSettings,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("поле {field}: {message}")]
pub struct ValidationError {
    pub field: &'static str,
    pub message: String,
}

impl ValidationError {
    fn new(field: &'static str, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }
}

const MAX_DIMENSION: u32 = 16_384;

fn validate_resize(
    resize: &crate::model::Resize,
    even_required: bool,
) -> Result<(), ValidationError> {
    for (name, value) in [
        ("resize.width", resize.width),
        ("resize.height", resize.height),
    ] {
        if let Some(v) = value {
            if v == 0 || v > MAX_DIMENSION {
                return Err(ValidationError::new(
                    name,
                    format!("размер должен быть в диапазоне 1..={MAX_DIMENSION}"),
                ));
            }
            if even_required && v % 2 != 0 {
                return Err(ValidationError::new(
                    name,
                    "для видео ширина и высота должны быть чётными (yuv420)".to_owned(),
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_photo_settings(s: &PhotoSettings) -> Result<(), ValidationError> {
    if !(1..=100).contains(&s.quality) {
        return Err(ValidationError::new(
            "quality",
            "качество должно быть 1..=100",
        ));
    }
    if !(1..=9).contains(&s.effort) {
        return Err(ValidationError::new("effort", "усилие должно быть 1..=9"));
    }
    if s.lossless && matches!(s.codec, PhotoCodec::Jpeg | PhotoCodec::Heic) {
        return Err(ValidationError::new(
            "lossless",
            "выбранный формат не поддерживает lossless-режим",
        ));
    }
    validate_resize(&s.resize, false)
}

pub fn validate_video_settings(s: &VideoSettings) -> Result<(), ValidationError> {
    match s.rate {
        VideoRate::Crf { crf } => {
            if crf > 63 {
                return Err(ValidationError::new("crf", "CRF должен быть 0..=63"));
            }
        }
        VideoRate::TargetBitrate { kbps } => {
            if !(100..=200_000).contains(&kbps) {
                return Err(ValidationError::new(
                    "bitrate",
                    "битрейт должен быть 100..=200000 кбит/с",
                ));
            }
        }
    }
    let (max_preset, preset_field) = match s.encoder {
        VideoEncoder::SvtAv1 => (13u8, "preset"),
        VideoEncoder::AomAv1 => (8u8, "preset"),
    };
    if s.preset > max_preset {
        return Err(ValidationError::new(
            preset_field,
            format!("пресет энкодера должен быть 0..={max_preset}"),
        ));
    }
    if s.film_grain > 100 {
        return Err(ValidationError::new(
            "film_grain",
            "зерно должно быть 0..=100",
        ));
    }
    if s.denoise > 3 {
        return Err(ValidationError::new("denoise", "денойз должен быть 0..=3"));
    }
    if s.sharpen > 3 {
        return Err(ValidationError::new(
            "sharpen",
            "резкость должна быть 0..=3",
        ));
    }
    if !(16..=512).contains(&s.audio.bitrate_kbps) {
        return Err(ValidationError::new(
            "audio.bitrate_kbps",
            "аудио-битрейт должен быть 16..=512 кбит/с",
        ));
    }
    if matches!(s.container, Container::Webm)
        && matches!(s.audio.codec, AudioCodec::Copy | AudioCodec::Aac)
    {
        // WebM допускает Opus/Vorbis; Copy и AAC могут быть несовместимы.
        return Err(ValidationError::new(
            "audio.codec",
            "WebM требует аудио Opus (Copy/AAC могут быть несовместимы)",
        ));
    }
    if matches!(s.container, Container::Webm)
        && matches!(s.encoder, VideoEncoder::SvtAv1 | VideoEncoder::AomAv1)
    {
        // ok: оба AV1-энкодера совместимы с WebM
    }
    if matches!(s.bit_depth, BitDepth::Eight | BitDepth::Ten) {
        // допустимые глубины для AV1
    }
    validate_resize(&s.resize, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AudioSettings, Resize};

    #[test]
    fn photo_bounds() {
        let s = PhotoSettings {
            quality: 0,
            ..PhotoSettings::default()
        };
        assert_eq!(validate_photo_settings(&s).unwrap_err().field, "quality");
        let s = PhotoSettings {
            quality: 101,
            ..PhotoSettings::default()
        };
        assert!(validate_photo_settings(&s).is_err());
        let s = PhotoSettings {
            effort: 10,
            ..PhotoSettings::default()
        };
        assert_eq!(validate_photo_settings(&s).unwrap_err().field, "effort");
        let s = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            lossless: true,
            ..PhotoSettings::default()
        };
        assert_eq!(validate_photo_settings(&s).unwrap_err().field, "lossless");
    }

    #[test]
    fn photo_resize_bounds() {
        let s = PhotoSettings {
            resize: Resize {
                width: Some(0),
                height: None,
            },
            ..PhotoSettings::default()
        };
        assert_eq!(
            validate_photo_settings(&s).unwrap_err().field,
            "resize.width"
        );
        let s = PhotoSettings {
            resize: Resize {
                width: Some(3840),
                height: Some(2160),
            },
            ..PhotoSettings::default()
        };
        assert!(validate_photo_settings(&s).is_ok());
    }

    #[test]
    fn video_bounds() {
        let s = VideoSettings {
            rate: VideoRate::Crf { crf: 64 },
            ..VideoSettings::default()
        };
        assert_eq!(validate_video_settings(&s).unwrap_err().field, "crf");
        let s = VideoSettings {
            rate: VideoRate::TargetBitrate { kbps: 50 },
            ..VideoSettings::default()
        };
        assert_eq!(validate_video_settings(&s).unwrap_err().field, "bitrate");
        let s = VideoSettings {
            preset: 14,
            ..VideoSettings::default()
        };
        assert_eq!(validate_video_settings(&s).unwrap_err().field, "preset");
        let s = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            preset: 9,
            ..VideoSettings::default()
        };
        assert!(validate_video_settings(&s).is_err());
        let s = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            preset: 4,
            denoise: 4,
            ..VideoSettings::default()
        };
        assert_eq!(validate_video_settings(&s).unwrap_err().field, "denoise");
    }

    #[test]
    fn webm_requires_opus() {
        let s = VideoSettings {
            container: Container::Webm,
            audio: AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        };
        assert_eq!(
            validate_video_settings(&s).unwrap_err().field,
            "audio.codec"
        );
        let s = VideoSettings {
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 128,
            },
            ..s.clone()
        };
        assert!(validate_video_settings(&s).is_ok());
    }

    #[test]
    fn video_resize_must_be_even() {
        let s = VideoSettings {
            resize: Resize {
                width: Some(1921),
                height: None,
            },
            ..VideoSettings::default()
        };
        assert_eq!(
            validate_video_settings(&s).unwrap_err().field,
            "resize.width"
        );
        let s = VideoSettings {
            resize: Resize {
                width: Some(1920),
                height: Some(1080),
            },
            ..VideoSettings::default()
        };
        assert!(validate_video_settings(&s).is_ok());
    }
}
