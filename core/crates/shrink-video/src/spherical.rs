//! Детекция 360°/spherical-метаданных видео (шаг 16).
//!
//! Источники: ffprobe side data `Spherical Mapping` (MP4 `sv3d`/`vexu`, Matroska
//! `Projection`), а также теги потока с признаками equirectangular/spherical.

use crate::verify::VideoProbe;

/// Есть ли у видео spherical/360-метаданные.
#[must_use]
pub fn has_spherical(probe: &VideoProbe) -> bool {
    if probe.spherical_projection.is_some()
        || probe
            .video_side_data_types
            .iter()
            .any(|kind| kind.to_ascii_lowercase().contains("spherical"))
    {
        return true;
    }
    probe.video_tags.iter().any(|(key, value)| {
        let k = key.to_ascii_lowercase();
        let v = value.to_ascii_lowercase();
        k.contains("spherical")
            || k.contains("projection")
            || v.contains("equirectangular")
            || v.contains("spherical")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_spherical_side_data_and_tag_fallback() {
        let mut probe = VideoProbe {
            spherical_projection: Some("equirectangular".to_owned()),
            ..VideoProbe::default()
        };
        assert!(has_spherical(&probe));
        probe.spherical_projection = None;
        probe
            .video_side_data_types
            .push("Spherical Mapping".to_owned());
        assert!(has_spherical(&probe));
        probe.video_side_data_types.clear();
        probe
            .video_tags
            .insert("projection".to_owned(), "equirectangular".to_owned());
        assert!(has_spherical(&probe));
        assert!(!has_spherical(&VideoProbe::default()));
    }
}
