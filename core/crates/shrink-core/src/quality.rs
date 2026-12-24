//! Таблицы кандидатов качества и пресетов для бенчмарка/документации (шаг 17).
//!
//! Источник истины для `scripts/quality-bench.toml` и `docs/quality-presets.md`:
//! приложение кодирует AV1 (SVT-AV1/libaom), JPEG XL, AVIF (libaom), WebP, JPEG и PNG;
//! HEVC (`libx265`) используется только как host-эталон в бенчмарке — в поставке
//! HEVC/HEIC-кодирование не подключено (шаг 11.2, `Unsupported`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualityCandidate {
    pub id: &'static str,
    pub title_ru: &'static str,
    pub codec: &'static str,
    /// Поддерживается ли кодирование в самом приложении.
    pub app_supported: bool,
    pub note_ru: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualityPreset {
    pub id: &'static str,
    pub title_ru: &'static str,
    pub description_ru: &'static str,
}

/// Кандидаты качества фото (совпадают с `[[photo_candidates]]` в quality-bench.toml).
pub const PHOTO_QUALITY_CANDIDATES: &[QualityCandidate] = &[
    QualityCandidate {
        id: "jxl_modern",
        title_ru: "JPEG XL — современный баланс",
        codec: "JPEG XL (libjxl)",
        app_supported: true,
        note_ru: "пресет ModernJxl: quality 90, effort 7, distance 1.0",
    },
    QualityCandidate {
        id: "jxl_lossless",
        title_ru: "JPEG XL lossless",
        codec: "JPEG XL (libjxl)",
        app_supported: true,
        note_ru: "пресет LosslessJxl: distance 0",
    },
    QualityCandidate {
        id: "avif_modern",
        title_ru: "AVIF — максимальная совместимость",
        codec: "AVIF (libaom-av1)",
        app_supported: true,
        note_ru: "пресет ModernAvif: quality 82 (CRF 18), effort 6",
    },
    QualityCandidate {
        id: "webp_legacy",
        title_ru: "WebP",
        codec: "WebP (libwebp)",
        app_supported: true,
        note_ru: "пресет LegacyWebp: quality 85",
    },
    QualityCandidate {
        id: "jpeg_legacy",
        title_ru: "JPEG",
        codec: "JPEG (mjpeg)",
        app_supported: true,
        note_ru: "пресет LegacyJpeg: quality 88 (q 5)",
    },
    QualityCandidate {
        id: "png_lossless",
        title_ru: "PNG lossless",
        codec: "PNG",
        app_supported: true,
        note_ru: "пресет LegacyPng: lossless, compression 6",
    },
    QualityCandidate {
        id: "hevc_ref",
        title_ru: "HEVC (host-эталон)",
        codec: "HEVC (libx265)",
        app_supported: false,
        note_ru: "только сравнение на host; HEIC/HEVC-кодирование в приложении Unsupported",
    },
];

/// Видео-пресеты приложения (совпадают с `[[video_presets]]` без host-эталона).
pub const VIDEO_QUALITY_PRESETS: &[QualityPreset] = &[
    QualityPreset {
        id: "film_archive",
        title_ru: "Плёночный архив",
        description_ru: "AV1 10-бит CRF 24, preset 5, film grain 12, nlmeans 1, deband, unsharp 1, MP4",
    },
    QualityPreset {
        id: "balanced",
        title_ru: "Баланс",
        description_ru: "AV1 10-бит CRF 28, preset 6, film grain 8, nlmeans 1, unsharp 1, MP4",
    },
    QualityPreset {
        id: "max_compression",
        title_ru: "Максимум сжатия",
        description_ru: "AV1 10-бит CRF 34, preset 7, film grain 6, nlmeans 2, deband, unsharp 1, MKV",
    },
    QualityPreset {
        id: "custom",
        title_ru: "Пользовательский",
        description_ru: "AV1 10-бит CRF 28, preset 6, без фильтров/зерна, MP4 (базовые VideoSettings)",
    },
];

/// Кандидаты качества видео (включая host-эталон HEVC).
pub const VIDEO_QUALITY_CANDIDATES: &[QualityCandidate] = &[
    QualityCandidate {
        id: "av1_svt",
        title_ru: "AV1 (SVT-AV1)",
        codec: "AV1 (libsvtav1)",
        app_supported: true,
        note_ru: "основной энкодер приложения, 4 пресета",
    },
    QualityCandidate {
        id: "hevc_ref",
        title_ru: "HEVC (host-эталон)",
        codec: "HEVC (libx265)",
        app_supported: false,
        note_ru: "только сравнение на host; в поставке видео кодируется только в AV1",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_cover_all_app_formats_and_host_hevc_reference() {
        for id in [
            "jxl_modern",
            "jxl_lossless",
            "avif_modern",
            "webp_legacy",
            "jpeg_legacy",
            "png_lossless",
        ] {
            let candidate = PHOTO_QUALITY_CANDIDATES
                .iter()
                .find(|c| c.id == id)
                .unwrap_or_else(|| panic!("нет фото-кандидата {id}"));
            assert!(candidate.app_supported);
        }
        let hevc = PHOTO_QUALITY_CANDIDATES
            .iter()
            .find(|c| c.id == "hevc_ref")
            .unwrap();
        assert!(!hevc.app_supported);
        let video_ids: Vec<&str> = VIDEO_QUALITY_PRESETS.iter().map(|p| p.id).collect();
        assert_eq!(
            video_ids,
            vec!["film_archive", "balanced", "max_compression", "custom"]
        );
        for preset in VIDEO_QUALITY_PRESETS {
            assert!(!preset.title_ru.is_empty());
        }
        assert!(
            VIDEO_QUALITY_CANDIDATES
                .iter()
                .any(|c| c.id == "hevc_ref" && !c.app_supported)
        );
    }
}
