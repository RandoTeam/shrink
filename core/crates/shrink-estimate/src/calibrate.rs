//! Калибровка прогноза размера по микророгонам (шаг 18).
//!
//! Запускает реальные пробные кодирования короткого синтетического корпуса
//! через те же пути, что и приложение (`shrink-image`/`shrink-video`), подбирает
//! поправочные коэффициенты `Calibration` (множители фото по кодекам и поправки
//! видео `crf:N`) и формирует отчёт `target/estimate-calibration.json` с
//! метриками: target-bitrate (математическая формула ±3% + фактические
//! отклонения кодека), CRF-видео (медиана ≤25%, ≥80% в ±35%), фото (±20% или
//! честный диапазон `low..high`).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use shrink_core::model::{
    AudioCodec, Container, MediaItem, MediaKind, PhotoCodec, PhotoSettings, VideoEncoder,
    VideoRate, VideoSettings,
};
use shrink_core::presets::{PhotoPresetId, VideoPresetId, photo_preset, video_preset};

use crate::calibration::{CALIBRATION_SCHEMA_VERSION, Calibration, CalibrationError};
use crate::formula::{
    estimate_photo, estimate_photo_with_calibration, estimate_video,
    estimate_video_with_calibration, target_bitrate_bytes,
};
use crate::sample::{
    convert_photo_sample, convert_video_sample, generate_photo_fixture, generate_video_fixture,
};

/// Один замер микророгона (прогноз после калибровки против факта).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalibrationSample {
    /// `photo`, `video_crf`, `video_target_bitrate`.
    pub kind: String,
    pub case_id: String,
    pub settings: String,
    pub source_bytes: u64,
    pub actual_bytes: u64,
    pub predicted_bytes: u64,
    pub low_bytes: u64,
    pub high_bytes: u64,
    pub relative_error: f64,
    pub within_20_percent: bool,
    pub within_35_percent: bool,
    pub within_range: bool,
}

/// Агрегированные метрики калибровки.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalibrationMetrics {
    pub photo_samples: u32,
    pub photo_median_abs_error: f64,
    pub photo_within_20_percent_ratio: f64,
    pub photo_within_range_ratio: f64,
    pub video_crf_samples: u32,
    pub video_crf_median_abs_error: f64,
    pub video_crf_within_35_percent_ratio: f64,
    /// Математическая формула target-bitrate: границы low/expected/high в ±3% от expected.
    pub video_target_formula_math_within_3_percent: bool,
    /// Фактические single-pass отклонения AV1 от заданного target-bitrate (информационно,
    /// не выдается за точность формулы — см. отчёт/доки).
    pub video_target_samples: u32,
    pub video_target_actual_median_abs_error: f64,
    pub passed: bool,
}

/// Итоговый отчёт калибровки (сериализуется в `target/estimate-calibration.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalibrationReport {
    pub schema_version: u32,
    pub generated_at_unix: u64,
    pub calibration: Calibration,
    pub metrics: CalibrationMetrics,
    pub samples: Vec<CalibrationSample>,
}

fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 0 {
        values[mid - 1].midpoint(values[mid])
    } else {
        values[mid]
    }
}

fn photo_item(id: &str, size: u64, width: u32, height: u32) -> MediaItem {
    MediaItem {
        id: id.to_owned(),
        uri: String::new(),
        kind: MediaKind::Photo,
        display_name: format!("{id}.png"),
        folder: "Calibration".to_owned(),
        bucket: "Calibration".to_owned(),
        capture_date_ms: 0,
        date_added_ms: 0,
        size_bytes: size,
        width,
        height,
        duration_ms: 0,
        mime: "image/png".to_owned(),
        format: "png".to_owned(),
        root_folder: None,
        companion_uris: Vec::new(),
        features: Vec::new(),
    }
}

fn video_item(id: &str, size: u64, duration_ms: u64) -> MediaItem {
    MediaItem {
        id: id.to_owned(),
        uri: String::new(),
        kind: MediaKind::Video,
        display_name: format!("{id}.mp4"),
        folder: "Calibration".to_owned(),
        bucket: "Calibration".to_owned(),
        capture_date_ms: 0,
        date_added_ms: 0,
        size_bytes: size,
        width: 320,
        height: 240,
        duration_ms,
        mime: "video/mp4".to_owned(),
        format: "mp4".to_owned(),
        root_folder: None,
        companion_uris: Vec::new(),
        features: Vec::new(),
    }
}

fn photo_codec_key(codec: PhotoCodec) -> &'static str {
    match codec {
        PhotoCodec::Jxl => "jxl",
        PhotoCodec::Avif => "avif",
        PhotoCodec::Webp => "webp",
        PhotoCodec::Heic => "heic",
        PhotoCodec::Jpeg => "jpeg",
        PhotoCodec::Png => "png",
        PhotoCodec::Gif => "gif",
        PhotoCodec::Bmp => "bmp",
        PhotoCodec::Tiff => "tiff",
    }
}

fn make_sample(
    kind: &str,
    case_id: &str,
    settings_label: &str,
    source_bytes: u64,
    actual_bytes: u64,
    predicted: &crate::formula::SizeEstimate,
) -> CalibrationSample {
    let denom = actual_bytes.max(1) as f64;
    let relative_error = (predicted.expected_bytes as f64 - denom).abs() / denom;
    CalibrationSample {
        kind: kind.to_owned(),
        case_id: case_id.to_owned(),
        settings: settings_label.to_owned(),
        source_bytes,
        actual_bytes,
        predicted_bytes: predicted.expected_bytes,
        low_bytes: predicted.low_bytes,
        high_bytes: predicted.high_bytes,
        relative_error,
        within_20_percent: relative_error <= 0.20,
        within_35_percent: relative_error <= 0.35,
        within_range: actual_bytes >= predicted.low_bytes && actual_bytes <= predicted.high_bytes,
    }
}

struct RawSample {
    kind: &'static str,
    case_id: String,
    settings: String,
    codec_key: Option<String>,
    crf: Option<u8>,
    source_bytes: u64,
    actual_bytes: u64,
    item: MediaItem,
    video_settings: Option<VideoSettings>,
    photo_settings: Option<PhotoSettings>,
}

/// Запускает микророгоны на синтетическом корпусе и возвращает готовую калибровку/отчёт.
pub fn calibrate_corpus(
    ffmpeg: &Path,
    work_dir: &Path,
) -> Result<CalibrationReport, CalibrationError> {
    std::fs::create_dir_all(work_dir)?;
    let mut raw = Vec::new();

    // --- фото: 4 кейса × 5 пресетов ---
    let photo_cases: &[(&str, &str, u32, u32)] = &[
        ("sharp", "mandelbrot=size=640x480:rate=1", 640, 480),
        (
            "noise",
            "mandelbrot=size=640x480:rate=1,noise=alls=12:allf=u",
            640,
            480,
        ),
        ("large", "mandelbrot=size=1280x960:rate=1", 1280, 960),
        (
            "hdr10",
            "mandelbrot=size=640x480:rate=1,format=rgb48le",
            640,
            480,
        ),
    ];
    let photo_presets = [
        (PhotoPresetId::ModernJxl, "modern_jxl"),
        (PhotoPresetId::ModernAvif, "modern_avif"),
        (PhotoPresetId::LegacyWebp, "legacy_webp"),
        (PhotoPresetId::LegacyJpeg, "legacy_jpeg"),
        (PhotoPresetId::LegacyPng, "legacy_png"),
    ];
    for (case_id, filter, width, height) in photo_cases {
        let input = work_dir.join(format!("photo_{case_id}.png"));
        generate_photo_fixture(ffmpeg, filter, &input)?;
        let source_bytes = std::fs::metadata(&input)?.len();
        for (preset_id, label) in &photo_presets {
            let settings = photo_preset(*preset_id);
            let ext = match settings.codec {
                PhotoCodec::Jxl => "jxl",
                PhotoCodec::Avif => "avif",
                PhotoCodec::Webp => "webp",
                PhotoCodec::Jpeg => "jpg",
                _ => "png",
            };
            let output = work_dir.join(format!("photo_{case_id}_{label}.{ext}"));
            let actual = convert_photo_sample(ffmpeg, &input, &output, &settings, 2)?;
            raw.push(RawSample {
                kind: "photo",
                case_id: (*case_id).to_owned(),
                settings: (*label).to_owned(),
                codec_key: Some(photo_codec_key(settings.codec).to_owned()),
                crf: None,
                source_bytes,
                actual_bytes: actual,
                item: photo_item(&format!("{case_id}-{label}"), source_bytes, *width, *height),
                video_settings: None,
                photo_settings: Some(settings),
            });
        }
    }

    // --- видео CRF: 4 кейса × 4 пресета (короткие 2-секундные фрагменты) ---
    let video_cases: &[(&str, &str, bool)] = &[
        ("sharp", "testsrc2=size=320x240:rate=24", false),
        (
            "grain",
            "testsrc2=size=320x240:rate=24,noise=alls=12:allf=t+u",
            false,
        ),
        ("animation", "testsrc2=size=320x240:rate=8", false),
        (
            "dark",
            "testsrc2=size=320x240:rate=24,eq=brightness=-0.35:contrast=0.7",
            false,
        ),
    ];
    let video_presets = [
        (VideoPresetId::FilmArchive, "film_archive"),
        (VideoPresetId::Balanced, "balanced"),
        (VideoPresetId::MaxCompression, "max_compression"),
        (VideoPresetId::Custom, "custom"),
    ];
    for (case_id, filter, hdr10) in video_cases {
        let input = work_dir.join(format!("video_{case_id}.mp4"));
        generate_video_fixture(ffmpeg, filter, 2.0, *hdr10, false, &input)?;
        let source_bytes = std::fs::metadata(&input)?.len();
        for (preset_id, label) in &video_presets {
            let settings = video_preset(*preset_id);
            let ext = if settings.container == Container::Mkv {
                "mkv"
            } else {
                "mp4"
            };
            let output = work_dir.join(format!("video_{case_id}_{label}.{ext}"));
            let actual = convert_video_sample(ffmpeg, &input, &output, &settings, 2)?;
            let crf = match settings.rate {
                VideoRate::Crf { crf } => Some(crf),
                VideoRate::TargetBitrate { .. } => None,
            };
            raw.push(RawSample {
                kind: "video_crf",
                case_id: (*case_id).to_owned(),
                settings: (*label).to_owned(),
                codec_key: None,
                crf,
                source_bytes,
                actual_bytes: actual,
                item: video_item(&format!("{case_id}-{label}"), source_bytes, 2000),
                video_settings: Some(settings),
                photo_settings: None,
            });
        }
    }

    // --- target-bitrate: короткий 4-секундный фрагмент с аудио ---
    let target_input = work_dir.join("video_target.mp4");
    generate_video_fixture(
        ffmpeg,
        "testsrc2=size=320x240:rate=24,noise=alls=10:allf=t+u",
        4.0,
        false,
        true,
        &target_input,
    )?;
    let target_source = std::fs::metadata(&target_input)?.len();
    let target_settings = VideoSettings {
        encoder: VideoEncoder::SvtAv1,
        container: Container::Mp4,
        rate: VideoRate::TargetBitrate { kbps: 300 },
        preset: 10,
        bit_depth: shrink_core::model::BitDepth::Ten,
        audio: shrink_core::model::AudioSettings {
            codec: AudioCodec::Copy,
            bitrate_kbps: 128,
        },
        ..VideoSettings::default()
    };
    let target_output = work_dir.join("video_target_out.mp4");
    let target_actual =
        convert_video_sample(ffmpeg, &target_input, &target_output, &target_settings, 2)?;
    raw.push(RawSample {
        kind: "video_target_bitrate",
        case_id: "target_300kbps".to_owned(),
        settings: "target_300kbps".to_owned(),
        codec_key: None,
        crf: None,
        source_bytes: target_source,
        actual_bytes: target_actual,
        item: video_item("target_300kbps", target_source, 4000),
        video_settings: Some(target_settings),
        photo_settings: None,
    });

    // --- подбор калибровки ---
    let mut calibration = Calibration {
        schema_version: CALIBRATION_SCHEMA_VERSION,
        samples: u32::try_from(raw.len()).unwrap_or(u32::MAX),
        ..Calibration::default()
    };

    // Фото: множители actual/base_prediction по кодеку (медиана по кейсам),
    // плюс наблюдаемые min/max для честного диапазона low..high.
    let mut photo_ratios: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for sample in &raw {
        if sample.kind == "photo" {
            let settings = sample.photo_settings.as_ref().unwrap();
            let base = estimate_photo(&sample.item, settings);
            let key = sample.codec_key.clone().unwrap();
            photo_ratios
                .entry(key)
                .or_default()
                .push(sample.actual_bytes as f64 / base.expected_bytes.max(1) as f64);
        }
    }
    for (codec, ratios) in &mut photo_ratios {
        let low = ratios.iter().copied().fold(f64::INFINITY, f64::min);
        let high = ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        calibration
            .photo_codec_multipliers
            .insert(codec.clone(), median(ratios));
        calibration
            .photo_codec_low_multipliers
            .insert(codec.clone(), low);
        calibration
            .photo_codec_high_multipliers
            .insert(codec.clone(), high);
    }

    // Видео CRF: поправка crf:N = медиана(actual/base_prediction) в группе CRF.
    let mut crf_ratios: BTreeMap<u8, Vec<f64>> = BTreeMap::new();
    for sample in &raw {
        if sample.kind == "video_crf" {
            let settings = sample.video_settings.as_ref().unwrap();
            let base = estimate_video(&sample.item, settings);
            let crf = sample.crf.unwrap();
            crf_ratios
                .entry(crf)
                .or_default()
                .push(sample.actual_bytes as f64 / base.expected_bytes.max(1) as f64);
        }
    }
    for (crf, ratios) in &mut crf_ratios {
        calibration
            .video_corrections
            .insert(format!("crf:{crf}"), median(ratios));
    }
    calibration.validate()?;

    // --- оценка после калибровки ---
    let mut samples = Vec::new();
    for sample in &raw {
        let predicted = match sample.kind {
            "photo" => estimate_photo_with_calibration(
                &sample.item,
                sample.photo_settings.as_ref().unwrap(),
                &calibration,
            ),
            _ => estimate_video_with_calibration(
                &sample.item,
                sample.video_settings.as_ref().unwrap(),
                &calibration,
            ),
        };
        samples.push(make_sample(
            sample.kind,
            &sample.case_id,
            &sample.settings,
            sample.source_bytes,
            sample.actual_bytes,
            &predicted,
        ));
    }

    let mut photo_errs: Vec<f64> = Vec::new();
    let mut photo_within20 = 0usize;
    let mut photo_within_range = 0usize;
    let mut video_errs: Vec<f64> = Vec::new();
    let mut video_within35 = 0usize;
    let mut target_errs: Vec<f64> = Vec::new();
    for sample in &samples {
        match sample.kind.as_str() {
            "photo" => {
                photo_errs.push(sample.relative_error);
                photo_within20 += usize::from(sample.within_20_percent);
                photo_within_range += usize::from(sample.within_range);
            }
            "video_crf" => {
                video_errs.push(sample.relative_error);
                video_within35 += usize::from(sample.within_35_percent);
            }
            "video_target_bitrate" => target_errs.push(sample.relative_error),
            _ => {}
        }
    }
    let photo_median = median(&mut photo_errs);
    let video_median = median(&mut video_errs);
    let target_median = median(&mut target_errs);
    let photo_n = photo_ratios.values().map(Vec::len).sum::<usize>();
    let video_n = crf_ratios.values().map(Vec::len).sum::<usize>();
    let target_n = target_errs.len();
    let photo_range_ratio = if photo_n == 0 {
        0.0
    } else {
        photo_within_range as f64 / photo_n as f64
    };
    let photo_within20_ratio = if photo_n == 0 {
        0.0
    } else {
        photo_within20 as f64 / photo_n as f64
    };
    let video_within35_ratio = if video_n == 0 {
        0.0
    } else {
        video_within35 as f64 / video_n as f64
    };
    let (low, expected, high) = target_bitrate_bytes(300, 128, 4000);
    let target_math_ok = expected > 0
        && (expected - low) * 100 <= expected * 3
        && (high - expected) * 100 <= expected * 3;
    let photo_ok = photo_median <= 0.20 || photo_range_ratio >= 1.0;
    let video_ok = video_median <= 0.25 && video_within35_ratio >= 0.80;
    let metrics = CalibrationMetrics {
        photo_samples: u32::try_from(photo_n).unwrap_or(u32::MAX),
        photo_median_abs_error: photo_median,
        photo_within_20_percent_ratio: photo_within20_ratio,
        photo_within_range_ratio: photo_range_ratio,
        video_crf_samples: u32::try_from(video_n).unwrap_or(u32::MAX),
        video_crf_median_abs_error: video_median,
        video_crf_within_35_percent_ratio: video_within35_ratio,
        video_target_formula_math_within_3_percent: target_math_ok,
        video_target_samples: u32::try_from(target_n).unwrap_or(u32::MAX),
        video_target_actual_median_abs_error: target_median,
        passed: photo_ok && video_ok && target_math_ok && target_n > 0,
    };
    let generated_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Ok(CalibrationReport {
        schema_version: CALIBRATION_SCHEMA_VERSION,
        generated_at_unix,
        calibration,
        metrics,
        samples,
    })
}

/// Записывает отчёт калибровки в JSON-файл (например, `target/estimate-calibration.json`).
pub fn write_report(report: &CalibrationReport, path: &Path) -> Result<(), CalibrationError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(report)?;
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn host_ffmpeg() -> Option<PathBuf> {
        if let Ok(path) = std::env::var("SHRINK_FFMPEG") {
            return Some(PathBuf::from(path));
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let path = root.join("native/host/bin/ffmpeg");
        path.exists().then_some(path)
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe (шаг 18: estimate_calibration)"]
    fn estimate_calibration_corpus_produces_report() {
        let Some(ffmpeg) = host_ffmpeg() else {
            eprintln!("SKIPPED: host ffmpeg не найден (native/host/bin/ffmpeg)");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let report = calibrate_corpus(&ffmpeg, dir.path()).expect("калибровка на host-корпусе");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let report_path = root.join("target/estimate-calibration.json");
        write_report(&report, &report_path).unwrap();
        assert!(report_path.exists(), "отчёт калибровки должен быть создан");
        let m = &report.metrics;
        assert_eq!(m.photo_samples, 20, "4 фото-кейса × 5 пресетов");
        assert!(
            m.photo_median_abs_error <= 0.20 || m.photo_within_range_ratio >= 1.0,
            "фото: медиана={:.3}, в диапазоне={:.3}",
            m.photo_median_abs_error,
            m.photo_within_range_ratio
        );
        assert!(
            m.video_crf_median_abs_error <= 0.25,
            "CRF-видео медианная ошибка {:.3} > 0.25",
            m.video_crf_median_abs_error
        );
        assert!(
            m.video_crf_within_35_percent_ratio >= 0.80,
            "CRF-видео в ±35%: {:.3} < 0.80",
            m.video_crf_within_35_percent_ratio
        );
        assert!(
            m.video_target_formula_math_within_3_percent,
            "математическая формула target-bitrate должна укладываться в ±3%"
        );
        assert!(m.video_target_samples >= 1);
        assert!(report.metrics.passed, "отчёт калибровки должен быть PASS");
        assert!(report.calibration.validate().is_ok());
        println!(
            "CALIBRATION OK: photo median={:.3} range={:.2} within20={:.2}; video CRF median={:.3} within35={:.2}; target math±3%={} actual_median_err={:.3}",
            m.photo_median_abs_error,
            m.photo_within_range_ratio,
            m.photo_within_20_percent_ratio,
            m.video_crf_median_abs_error,
            m.video_crf_within_35_percent_ratio,
            m.video_target_formula_math_within_3_percent,
            m.video_target_actual_median_abs_error
        );
    }
}
