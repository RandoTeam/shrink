//! Детекция HDR-метаданных видео по сводке ffprobe и цветовые аргументы FFmpeg (шаг 16).

use crate::verify::VideoProbe;

/// HDR10: PQ (SMPTE ST 2084) transfer.
#[must_use]
pub fn is_hdr10(probe: &VideoProbe) -> bool {
    probe.color_transfer.as_deref() == Some("smpte2084")
}

/// HLG: ARIB STD-B67 transfer.
#[must_use]
pub fn is_hlg(probe: &VideoProbe) -> bool {
    probe.color_transfer.as_deref() == Some("arib-std-b67")
}

/// Mastering display / content light level (HDR mastering metadata).
#[must_use]
pub fn has_mastering_metadata(probe: &VideoProbe) -> bool {
    probe.video_side_data_types.iter().any(|kind| {
        kind.eq_ignore_ascii_case("Mastering display metadata")
            || kind.eq_ignore_ascii_case("Content light level metadata")
    })
}

/// HDR10+ dynamic metadata (SMPTE ST 2094-40).
#[must_use]
pub fn has_hdr10_plus(probe: &VideoProbe) -> bool {
    probe.video_side_data_types.iter().any(|kind| {
        kind.to_ascii_lowercase()
            .contains("hdr10+ dynamic metadata")
    })
}

/// Dolby Vision configuration/RPU (конфигурационный side data).
#[must_use]
pub fn has_dolby_vision(probe: &VideoProbe) -> bool {
    probe.video_side_data_types.iter().any(|kind| {
        let lower = kind.to_ascii_lowercase();
        lower.contains("dovi configuration") || lower.contains("dolby vision")
    })
}

fn known(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty() && !matches!(*v, "unknown" | "reserved" | "unspecified"))
        .map(str::to_owned)
}

/// Явные цветовые аргументы FFmpeg для сохранения color primaries/transfer/matrix/range.
#[must_use]
pub fn color_tag_args(probe: &VideoProbe) -> Vec<(String, String)> {
    let mut args = Vec::new();
    let pairs = [
        ("-color_primaries", known(probe.color_primaries.as_deref())),
        ("-color_trc", known(probe.color_transfer.as_deref())),
        ("-colorspace", known(probe.color_space.as_deref())),
        ("-color_range", known(probe.color_range.as_deref())),
    ];
    for (flag, value) in pairs {
        if let Some(value) = value {
            args.push((flag.to_owned(), value));
        }
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(transfer: &str, side: &[&str]) -> VideoProbe {
        VideoProbe {
            color_primaries: Some("bt2020".to_owned()),
            color_transfer: Some(transfer.to_owned()),
            color_space: Some("bt2020nc".to_owned()),
            color_range: Some("tv".to_owned()),
            video_side_data_types: side.iter().map(|s| (*s).to_owned()).collect(),
            ..VideoProbe::default()
        }
    }

    #[test]
    fn detects_hdr10_hlg_mastering_hdr10plus_dv() {
        let hdr10 = probe(
            "smpte2084",
            &["Mastering display metadata", "Content light level metadata"],
        );
        assert!(is_hdr10(&hdr10));
        assert!(!is_hlg(&hdr10));
        assert!(has_mastering_metadata(&hdr10));
        assert!(!has_hdr10_plus(&hdr10));
        assert!(!has_dolby_vision(&hdr10));
        let args = color_tag_args(&hdr10);
        assert!(
            args.windows(1)
                .any(|a| a[0].0 == "-color_trc" && a[0].1 == "smpte2084")
        );
        assert!(
            args.iter()
                .any(|(k, v)| k == "-colorspace" && v == "bt2020nc")
        );

        let hlg = probe("arib-std-b67", &[]);
        assert!(is_hlg(&hlg));
        assert!(!is_hdr10(&hlg));

        let hdr10plus = probe("smpte2084", &["HDR10+ Dynamic Metadata (SMPTE 2094-40)"]);
        assert!(has_hdr10_plus(&hdr10plus));

        let dv = probe("smpte2084", &["DOVI configuration record"]);
        assert!(has_dolby_vision(&dv));
    }

    #[test]
    fn skips_unknown_color_tags() {
        let p = VideoProbe {
            color_transfer: Some("unknown".to_owned()),
            color_primaries: Some("bt709".to_owned()),
            ..VideoProbe::default()
        };
        let args = color_tag_args(&p);
        assert!(args.iter().any(|(k, _)| k == "-color_primaries"));
        assert!(!args.iter().any(|(k, _)| k == "-color_trc"));
    }
}
