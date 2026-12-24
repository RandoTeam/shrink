//! `shrink-image` — конвертация изображений через FFmpeg CLI-путь (ADR 0002).
//!
//! Поддерживает современные (JPEG XL, AVIF, WebP) и старые (JPEG, PNG, GIF, BMP, TIFF)
//! форматы, Lanczos-ресайз, выбор потоков и метаданные. HEIC-кодирование честно
//! возвращает `Unsupported`, пока в сборке нет совместимого энкодера.

pub mod animation;
pub mod features;
pub mod gainmap;
pub mod matrix;
pub mod metadata_preserve;
pub mod metrics;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use shrink_core::validation::validate_photo_settings;
use shrink_core::{
    FeatureId, FeatureOutcome, FeaturePlan, MediaItem, MediaKind, PhotoCodec, PhotoSettings,
    Resize, resolve_photo_features,
};
use shrink_exec::{ExecError, ManagedProcess};
use thiserror::Error;

use crate::metadata_preserve::{
    JpegMetadataKeep, JpegSegmentPolicy, RewriteOutputKeep, rewrite_jpeg_metadata,
    select_jpeg_segments, verify_feature_plan,
};

const MAX_DISTANCE: f32 = 15.0;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("некорректные настройки: {0}")]
    Validation(String),
    #[error("неподдерживаемый формат/параметры: {0}")]
    Unsupported(String),
    #[error("ошибка запуска/управления процессом: {0}")]
    Exec(#[from] ExecError),
    #[error("ffmpeg завершился с кодом {code:?}: {stderr}")]
    Process { code: Option<i32>, stderr: String },
    #[error("ошибка файловой системы ({path}): {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("результат отсутствует или пуст: {0}")]
    EmptyOutput(String),
    #[error("ошибка нативного декодирования: {0}")]
    NativeDecode(String),
    #[error("запуск заблокирован политикой дополнений: {0}")]
    FeatureBlocked(String),
    #[error("post-probe не подтвердил сохранение/удаление дополнения: {0}")]
    FeatureVerification(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoConversionResult {
    pub output: PathBuf,
    pub bytes: u64,
    pub codec: PhotoCodec,
}

fn push_pair(args: &mut Vec<String>, key: &str, value: impl Into<String>) {
    args.push(key.to_owned());
    args.push(value.into());
}

/// Дистанция JPEG XL из качества 1..=100 (0 — lossless).
#[must_use]
pub fn jxl_distance(settings: &PhotoSettings) -> f32 {
    if settings.lossless {
        0.0
    } else {
        ((100.0 - f32::from(settings.quality)) * 0.1).clamp(0.0, MAX_DISTANCE)
    }
}

/// CRF AVIF (libaom) из качества 1..=100.
#[must_use]
pub fn avif_crf(settings: &PhotoSettings) -> u8 {
    if settings.lossless {
        return 0;
    }
    (8.0 + (100.0 - f32::from(settings.quality)) * 0.6)
        .round()
        .clamp(0.0, 63.0) as u8
}

/// cpu-used для libaom из усилия 1..=9 (больше усилие → меньше cpu-used).
#[must_use]
pub fn aom_cpu_used(settings: &PhotoSettings) -> u8 {
    let effort = u32::from(settings.effort.clamp(1, 9));
    u8::try_from(9u32.saturating_sub(effort).min(8)).unwrap_or(8)
}

/// JPEG qscale (2 — лучшее качество, 31 — худшее).
#[must_use]
pub fn jpeg_qscale(settings: &PhotoSettings) -> u8 {
    let q = f32::from(settings.quality.clamp(1, 100));
    (31.0 - q * 0.29).round().clamp(2.0, 31.0) as u8
}

fn resize_filter(settings: &PhotoSettings) -> Option<String> {
    let w = settings.resize.width;
    let h = settings.resize.height;
    match (w, h) {
        (None, None) => None,
        (Some(w), Some(h)) => Some(format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos"
        )),
        (Some(w), None) => Some(format!("scale={w}:-1:flags=lanczos")),
        (None, Some(h)) => Some(format!("scale=-1:{h}:flags=lanczos")),
    }
}

/// Контекст источника для сборки аргументов FFmpeg (шаг 13: анимации/политики).
#[derive(Debug, Clone, Copy, Default)]
struct BuildContext {
    animated_source: bool,
    animation_preserved: bool,
    /// Политика метаданных требует `-map_metadata -1` даже без strip-флагов настроек.
    strip_metadata_effective: bool,
    strip_gps_effective: bool,
}

/// Собирает аргументы FFmpeg для фото-конвертации (без shell).
pub fn build_photo_args(
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
) -> Result<Vec<String>, ImageError> {
    build_photo_args_ctx(input, output, settings, threads, BuildContext::default())
}

fn build_photo_args_ctx(
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
    ctx: BuildContext,
) -> Result<Vec<String>, ImageError> {
    validate_photo_settings(settings).map_err(|e| ImageError::Validation(e.to_string()))?;
    if matches!(settings.codec, PhotoCodec::Heic) {
        return Err(ImageError::Unsupported(
            "HEIC-кодирование недоступно в текущей сборке (нет совместимого энкодера)".to_owned(),
        ));
    }
    let threads = threads.max(1);
    let mut args: Vec<String> = vec![
        "-hide_banner".to_owned(),
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-progress".to_owned(),
        "pipe:1".to_owned(),
        "-nostats".to_owned(),
    ];
    args.push("-i".to_owned());
    args.push(input.to_string_lossy().into_owned());

    if let Some(vf) = resize_filter(settings) {
        push_pair(&mut args, "-vf", vf);
    }
    push_pair(&mut args, "-threads", threads.to_string());

    match settings.codec {
        PhotoCodec::Jxl => {
            push_pair(&mut args, "-c:v", "libjxl");
            push_pair(
                &mut args,
                "-effort",
                settings.effort.clamp(1, 9).to_string(),
            );
            push_pair(
                &mut args,
                "-distance",
                format!("{:.2}", jxl_distance(settings)),
            );
            if settings.chroma_444 {
                push_pair(&mut args, "-pix_fmt", "rgb48le");
            }
            push_pair(&mut args, "-frames:v", "1");
        }
        PhotoCodec::Avif => {
            push_pair(&mut args, "-c:v", "libaom-av1");
            push_pair(&mut args, "-crf", avif_crf(settings).to_string());
            push_pair(&mut args, "-b:v", "0");
            push_pair(&mut args, "-cpu-used", aom_cpu_used(settings).to_string());
            push_pair(&mut args, "-row-mt", "1");
            push_pair(&mut args, "-pix_fmt", "yuv420p");
            push_pair(&mut args, "-frames:v", "1");
        }
        PhotoCodec::Webp => {
            push_pair(&mut args, "-c:v", "libwebp");
            push_pair(&mut args, "-quality", settings.quality.to_string());
            push_pair(
                &mut args,
                "-lossless",
                u8::from(settings.lossless).to_string(),
            );
            push_pair(&mut args, "-compression_level", "4");
            if ctx.animated_source && !ctx.animation_preserved {
                push_pair(&mut args, "-frames:v", "1");
            }
        }
        PhotoCodec::Jpeg => {
            push_pair(&mut args, "-c:v", "mjpeg");
            push_pair(&mut args, "-q:v", jpeg_qscale(settings).to_string());
            push_pair(&mut args, "-pix_fmt", "yuvj420p");
            push_pair(&mut args, "-frames:v", "1");
        }
        PhotoCodec::Png => {
            if ctx.animation_preserved {
                push_pair(&mut args, "-c:v", "apng");
                push_pair(&mut args, "-plays", "0");
                push_pair(&mut args, "-f", "apng");
            } else {
                push_pair(&mut args, "-c:v", "png");
                if ctx.animated_source {
                    push_pair(&mut args, "-frames:v", "1");
                }
            }
            push_pair(
                &mut args,
                "-compression_level",
                settings.effort.clamp(0, 9).to_string(),
            );
        }
        PhotoCodec::Gif => {
            push_pair(&mut args, "-c:v", "gif");
            if ctx.animated_source && !ctx.animation_preserved {
                push_pair(&mut args, "-frames:v", "1");
            }
        }
        PhotoCodec::Bmp => {
            push_pair(&mut args, "-c:v", "bmp");
            push_pair(&mut args, "-frames:v", "1");
        }
        PhotoCodec::Tiff => {
            push_pair(&mut args, "-c:v", "tiff");
            push_pair(&mut args, "-frames:v", "1");
        }
        PhotoCodec::Heic => unreachable!("checked above"),
    }

    if settings.strip_metadata
        || settings.strip_gps
        || ctx.strip_metadata_effective
        || ctx.strip_gps_effective
    {
        push_pair(&mut args, "-map_metadata", "-1");
    } else {
        push_pair(&mut args, "-map_metadata", "0");
    }
    args.push(output.to_string_lossy().into_owned());
    Ok(args)
}

/// Декодирует RAW/HEIC-вход нативными библиотеками (шаг 12.2) во временный PAM,
/// который читает FFmpeg; для остальных форматов возвращает `None` (FFmpeg читает сам).
fn native_decode_if_needed(input: &Path) -> Result<Option<PathBuf>, ImageError> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static DECODE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    if !shrink_native::needs_native_decode(input) {
        return Ok(None);
    }
    if !shrink_native::linked() {
        return Err(ImageError::Unsupported(
            "вход RAW/HEIC требует слинкованных нативных image-libs (native/scripts/build-image-libs.sh)"
                .to_owned(),
        ));
    }
    let seq = DECODE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp = std::env::temp_dir().join(format!("shrink-decode-{}-{seq}.pam", std::process::id()));
    match shrink_native::decode_to_pam_file(input, &temp, 100_000_000) {
        Ok(_info) => Ok(Some(temp)),
        Err(shrink_native::NativeImageError::Unsupported(message)) => {
            Err(ImageError::Unsupported(message))
        }
        Err(error) => Err(ImageError::NativeDecode(error.to_string())),
    }
}

fn feature_outcome(plan: &FeaturePlan, feature: FeatureId) -> FeatureOutcome {
    plan.entries
        .iter()
        .find(|entry| entry.feature == feature)
        .map_or(FeatureOutcome::NotPresent, |entry| entry.outcome.clone())
}

fn gainmap_preserved(plan: &FeaturePlan) -> bool {
    plan.entries.iter().any(|entry| {
        gainmap::is_gainmap_feature(entry.feature) && entry.outcome == FeatureOutcome::Preserved
    })
}

fn build_plan_for_source(
    input: &Path,
    features: &BTreeSet<FeatureId>,
    settings: &PhotoSettings,
) -> Result<FeaturePlan, ImageError> {
    let item = MediaItem {
        id: "source".to_owned(),
        uri: String::new(),
        kind: MediaKind::Photo,
        display_name: input
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        folder: String::new(),
        bucket: String::new(),
        capture_date_ms: 0,
        date_added_ms: 0,
        size_bytes: 0,
        width: 0,
        height: 0,
        duration_ms: 0,
        mime: String::new(),
        format: input.extension().map_or_else(String::new, |ext| {
            ext.to_string_lossy().to_ascii_lowercase()
        }),
        root_folder: None,
        companion_uris: Vec::new(),
        features: features.iter().copied().collect(),
    };
    let plan = resolve_photo_features(std::slice::from_ref(&item), settings);
    if !plan.allowed {
        return Err(ImageError::FeatureBlocked(plan.reasons.join("; ")));
    }
    Ok(plan)
}

/// Проверяет, что выбранный формат реально поддерживает сохранение присутствующих
/// дополнений в текущей реализации; иначе возвращает типизированный `Unsupported`
/// (а не тихо теряет дополнение).
fn ensure_supported_features(
    plan: &FeaturePlan,
    settings: &PhotoSettings,
) -> Result<(), ImageError> {
    let codec = settings.codec;
    if gainmap_preserved(plan) {
        if codec != PhotoCodec::Jpeg {
            return Err(ImageError::Unsupported(format!(
                "сохранение gain map (Ultra HDR/ProXDR) в {codec:?} пока не реализовано: путь libultrahdr поддерживает JPEG; выберите JPEG или «Убрать» дополнение"
            )));
        }
        if feature_outcome(plan, FeatureId::ExifXmp) == FeatureOutcome::Removed {
            return Err(ImageError::Unsupported(
                "нельзя удалить XMP-метаданные, сохраняя gain map Ultra HDR/ProXDR: XMP описывает параметры gain map".to_owned(),
            ));
        }
    }
    if feature_outcome(plan, FeatureId::MotionPhoto) == FeatureOutcome::Preserved {
        if codec != PhotoCodec::Jpeg {
            return Err(ImageError::Unsupported(format!(
                "сохранение Motion/Live Photo в {codec:?} пока не реализовано: встроенное видео сохраняется в JPEG; выберите JPEG или «Убрать» дополнение"
            )));
        }
        if feature_outcome(plan, FeatureId::ExifXmp) != FeatureOutcome::Preserved {
            return Err(ImageError::Unsupported(
                "сохранение Motion Photo требует сохранить XMP-метаданные (GCamera:MicroVideo): нельзя удалить метаданные, сохраняя Motion Photo".to_owned(),
            ));
        }
    }
    if feature_outcome(plan, FeatureId::AnimatedImage) == FeatureOutcome::Preserved {
        match codec {
            PhotoCodec::Png | PhotoCodec::Gif | PhotoCodec::Webp => {}
            _ => {
                return Err(ImageError::Unsupported(format!(
                    "сохранение анимации в {codec:?} пока не реализовано: поддержаны GIF, WebP и APNG (PNG); выберите один из них или «Убрать» дополнение"
                )));
            }
        }
    }
    Ok(())
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<(), ImageError> {
    let mut process = ManagedProcess::spawn(ffmpeg, args)?;
    let outcome = process.wait()?;
    if !outcome.success {
        return Err(ImageError::Process {
            code: outcome.code,
            stderr: outcome.stderr_tail,
        });
    }
    Ok(())
}

fn file_len(path: &Path) -> Result<u64, ImageError> {
    std::fs::metadata(path)
        .map(|meta| meta.len())
        .map_err(|source| ImageError::Io {
            path: path.to_string_lossy().into_owned(),
            source,
        })
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn create(prefix: &str) -> Result<Self, ImageError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("shrink-{prefix}-{}-{seq}", std::process::id()));
        std::fs::create_dir_all(&path).map_err(|source| ImageError::Io {
            path: path.to_string_lossy().into_owned(),
            source,
        })?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn source_file_bytes(input: &Path) -> Result<Vec<u8>, ImageError> {
    std::fs::read(input).map_err(|source| ImageError::Io {
        path: input.to_string_lossy().into_owned(),
        source,
    })
}

fn needs_source_scan(features: &BTreeSet<FeatureId>) -> bool {
    features.iter().any(|feature| {
        matches!(
            feature,
            FeatureId::IccProfile
                | FeatureId::ExifXmp
                | FeatureId::GpsLocation
                | FeatureId::MotionPhoto
                | FeatureId::UltraHdrGainmap
                | FeatureId::HdrGainmapProxdr
        )
    })
}

fn write_parent_created(path: &Path, bytes: &[u8]) -> Result<(), ImageError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|source| ImageError::Io {
            path: parent.to_string_lossy().into_owned(),
            source,
        })?;
    }
    std::fs::write(path, bytes).map_err(|source| ImageError::Io {
        path: path.to_string_lossy().into_owned(),
        source,
    })
}

/// Пост-обработка JPEG-результата: перенос/удаление метаданных по плану,
/// добавление встроенного видео Motion Photo после EOI.
fn postprocess_jpeg_output(
    input: &Path,
    output: &Path,
    plan: &FeaturePlan,
    source_features: &BTreeSet<FeatureId>,
) -> Result<u64, ImageError> {
    let keep = JpegMetadataKeep::from_plan(plan);
    let source_bytes = if needs_source_scan(source_features) {
        source_file_bytes(input)?
    } else {
        Vec::new()
    };
    let policy = JpegSegmentPolicy {
        keep,
        // В обычном (не libultrahdr) пути собственный gain map не сохраняется.
        skip_gainmap_xmp: true,
        skip_motion_xmp: feature_outcome(plan, FeatureId::MotionPhoto) == FeatureOutcome::Removed,
    };
    let segments = select_jpeg_segments(&source_bytes, policy);
    let trailer = if feature_outcome(plan, FeatureId::MotionPhoto) == FeatureOutcome::Preserved {
        Some(features::motion_trailer(&source_bytes).ok_or_else(|| {
            ImageError::Unsupported(
                "Motion Photo: встроенный MP4 после EOI не найден во входном JPEG".to_owned(),
            )
        })?)
    } else {
        None
    };
    let output_bytes = source_file_bytes(output)?;
    let mut rewritten =
        rewrite_jpeg_metadata(&output_bytes, &segments, RewriteOutputKeep::default());
    if let Some(video) = trailer {
        rewritten.extend_from_slice(video);
    }
    write_parent_created(output, &rewritten)?;
    Ok(rewritten.len() as u64)
}

fn convert_standard(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
    plan: &FeaturePlan,
    source_features: &BTreeSet<FeatureId>,
) -> Result<PhotoConversionResult, ImageError> {
    let animated_source = source_features.contains(&FeatureId::AnimatedImage);
    let animation_preserved =
        feature_outcome(plan, FeatureId::AnimatedImage) == FeatureOutcome::Preserved;
    let strip_metadata_effective = [
        FeatureId::IccProfile,
        FeatureId::ExifXmp,
        FeatureId::GpsLocation,
    ]
    .iter()
    .any(|feature| feature_outcome(plan, *feature) == FeatureOutcome::Removed);
    let strip_gps_effective =
        feature_outcome(plan, FeatureId::GpsLocation) == FeatureOutcome::Removed;
    let ctx = BuildContext {
        animated_source,
        animation_preserved,
        strip_metadata_effective,
        strip_gps_effective,
    };
    let temp_input = native_decode_if_needed(input)?;
    let conversion = (|| -> Result<PhotoConversionResult, ImageError> {
        let effective_input = temp_input.as_deref().unwrap_or(input);
        let args = build_photo_args_ctx(effective_input, output, settings, threads, ctx)?;
        if let Some(parent) = output.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| ImageError::Io {
                path: parent.to_string_lossy().into_owned(),
                source,
            })?;
        }
        run_ffmpeg(ffmpeg, &args)?;
        let bytes = file_len(output)?;
        if bytes == 0 {
            return Err(ImageError::EmptyOutput(
                output.to_string_lossy().into_owned(),
            ));
        }
        Ok(PhotoConversionResult {
            output: output.to_path_buf(),
            bytes,
            codec: settings.codec,
        })
    })();
    if let Some(temp) = temp_input.as_deref() {
        let _ = std::fs::remove_file(temp);
    }
    let mut result = conversion?;
    if settings.codec == PhotoCodec::Jpeg {
        result.bytes = postprocess_jpeg_output(input, output, plan, source_features)?;
    }
    Ok(result)
}

fn map_uhdr_native_error(error: shrink_native::NativeImageError) -> ImageError {
    use shrink_native::NativeImageError as E;
    match error {
        E::Unsupported(message) | E::InvalidInput(message) => {
            ImageError::Unsupported(format!("libultrahdr: {message}"))
        }
        other => ImageError::NativeDecode(format!("libultrahdr: {other}")),
    }
}

fn sanitize_jpeg(path: &Path) -> Result<(), ImageError> {
    let bytes = source_file_bytes(path)?;
    let cleaned = rewrite_jpeg_metadata(&bytes, &[], RewriteOutputKeep::default());
    write_parent_created(path, &cleaned)
}

fn target_dims(width: u32, height: u32, resize: Resize) -> (u32, u32) {
    match (resize.width, resize.height) {
        (Some(w), Some(h)) => {
            let sw = f64::from(width.max(1));
            let sh = f64::from(height.max(1));
            let ratio = (f64::from(w) / sw).min(f64::from(h) / sh);
            let ow = (sw * ratio).floor().max(1.0) as u32;
            let oh = (sh * ratio).floor().max(1.0) as u32;
            (ow.min(w), oh.min(h))
        }
        (Some(w), None) => {
            let oh = ((u64::from(height) * u64::from(w) + u64::from(width) / 2)
                / u64::from(width.max(1)))
            .max(1) as u32;
            (w, oh)
        }
        (None, Some(h)) => {
            let ow = ((u64::from(width) * u64::from(h) + u64::from(height) / 2)
                / u64::from(height.max(1)))
            .max(1) as u32;
            (ow, h)
        }
        (None, None) => (width, height),
    }
}

/// Конвертация Ultra HDR/ProXDR JPEG → JPEG: libultrahdr извлекает base/gainmap,
/// FFmpeg перекодирует оба слоя по настройкам, libultrahdr собирает Ultra HDR JPEG
/// заново с исходными метаданными gain map; затем применяется политика метаданных.
fn convert_ultrahdr(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
    plan: &FeaturePlan,
    source_features: &BTreeSet<FeatureId>,
) -> Result<PhotoConversionResult, ImageError> {
    let components = shrink_native::ultrahdr_extract(input).map_err(map_uhdr_native_error)?;
    let temp_dir = TempDirGuard::create("uhdr")?;
    let base_in = temp_dir.path().join("base-in.jpg");
    let gainmap_in = temp_dir.path().join("gainmap-in.jpg");
    let base_out = temp_dir.path().join("base-out.jpg");
    let gainmap_out = temp_dir.path().join("gainmap-out.jpg");
    let raw_out = temp_dir.path().join("raw-out.jpg");
    write_parent_created(&base_in, &components.base_jpeg)?;
    write_parent_created(&gainmap_in, &components.gainmap_jpeg)?;

    let mut base_settings = settings.clone();
    base_settings.codec = PhotoCodec::Jpeg;
    base_settings.strip_metadata = true;
    base_settings.strip_gps = true;
    let base_args = build_photo_args_ctx(
        &base_in,
        &base_out,
        &base_settings,
        threads,
        BuildContext::default(),
    )?;
    run_ffmpeg(ffmpeg, &base_args)?;
    sanitize_jpeg(&base_out)?;

    let (base_w, base_h) = target_dims(components.width, components.height, settings.resize);
    let scaled_gm_w = ((u64::from(components.gainmap_width) * u64::from(base_w)
        + u64::from(components.width) / 2)
        / u64::from(components.width.max(1)))
    .max(1) as u32;
    let scaled_gm_h = ((u64::from(components.gainmap_height) * u64::from(base_h)
        + u64::from(components.height) / 2)
        / u64::from(components.height.max(1)))
    .max(1) as u32;
    let mut gainmap_args: Vec<String> = vec![
        "-hide_banner".to_owned(),
        "-nostdin".to_owned(),
        "-y".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-i".to_owned(),
        gainmap_in.to_string_lossy().into_owned(),
    ];
    if settings.resize.width.is_some() || settings.resize.height.is_some() {
        push_pair(
            &mut gainmap_args,
            "-vf",
            format!("scale={scaled_gm_w}:{scaled_gm_h}:flags=lanczos"),
        );
    }
    push_pair(&mut gainmap_args, "-threads", threads.max(1).to_string());
    push_pair(&mut gainmap_args, "-c:v", "mjpeg");
    push_pair(&mut gainmap_args, "-q:v", jpeg_qscale(settings).to_string());
    push_pair(&mut gainmap_args, "-pix_fmt", "yuvj420p");
    push_pair(&mut gainmap_args, "-frames:v", "1");
    push_pair(&mut gainmap_args, "-map_metadata", "-1");
    gainmap_args.push(gainmap_out.to_string_lossy().into_owned());
    run_ffmpeg(ffmpeg, &gainmap_args)?;
    sanitize_jpeg(&gainmap_out)?;

    shrink_native::ultrahdr_encode_jpeg(&base_out, &gainmap_out, &components.metadata, &raw_out)
        .map_err(map_uhdr_native_error)?;

    let raw_bytes = source_file_bytes(&raw_out)?;
    let source_bytes = if needs_source_scan(source_features) {
        source_file_bytes(input)?
    } else {
        Vec::new()
    };
    let keep = JpegMetadataKeep::from_plan(plan);
    let policy = JpegSegmentPolicy {
        keep,
        // Исходный XMP сохраняется: значения gain map не меняются, а libultrahdr
        // добавляет собственные ISO 21496-1/MPF (и XMP, если собран с UHDR_WRITE_XMP).
        skip_gainmap_xmp: false,
        skip_motion_xmp: feature_outcome(plan, FeatureId::MotionPhoto) == FeatureOutcome::Removed,
    };
    let segments = select_jpeg_segments(&source_bytes, policy);
    let icc_removed = feature_outcome(plan, FeatureId::IccProfile) == FeatureOutcome::Removed;
    let keep_output = RewriteOutputKeep {
        mpf: true,
        gainmap_xmp: true,
        icc: !keep.icc && !icc_removed,
    };
    let mut final_bytes = rewrite_jpeg_metadata(&raw_bytes, &segments, keep_output);
    if feature_outcome(plan, FeatureId::MotionPhoto) == FeatureOutcome::Preserved {
        let trailer = features::motion_trailer(&source_bytes).ok_or_else(|| {
            ImageError::Unsupported(
                "Motion Photo: встроенный MP4 после EOI не найден во входном JPEG".to_owned(),
            )
        })?;
        final_bytes.extend_from_slice(trailer);
    }
    write_parent_created(output, &final_bytes)?;
    Ok(PhotoConversionResult {
        output: output.to_path_buf(),
        bytes: final_bytes.len() as u64,
        codec: PhotoCodec::Jpeg,
    })
}

/// Конвертирует одно изображение. Вход и выход — пути файловой системы;
/// для Android сервис использует staging-путь с правильным расширением.
///
/// RAW/HEIC-вход сначала декодируется нативными библиотеками (`shrink-native`)
/// в промежуточный PAM (RGBA/RGB), затем конвертируется штатным FFmpeg-путём.
/// Дополнения фото (шаг 13) сохраняются/удаляются по `FeaturePlan` и проверяются
/// post-probe: Ultra HDR/ProXDR JPEG→JPEG через libultrahdr, Motion Photo JPEG→JPEG
/// (встроенный MP4 после EOI), ICC/EXIF/XMP/GPS, анимации (GIF/WebP/APNG) и альфа.
pub fn convert_photo(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
) -> Result<PhotoConversionResult, ImageError> {
    validate_photo_settings(settings).map_err(|e| ImageError::Validation(e.to_string()))?;
    if matches!(settings.codec, PhotoCodec::Heic) {
        return Err(ImageError::Unsupported(
            "HEIC-кодирование недоступно в текущей сборке (нет совместимого энкодера)".to_owned(),
        ));
    }
    let source_features = features::detect_photo_features(input)?;
    let plan = build_plan_for_source(input, &source_features, settings)?;
    ensure_supported_features(&plan, settings)?;
    let result = if gainmap_preserved(&plan) {
        convert_ultrahdr(
            ffmpeg,
            input,
            output,
            settings,
            threads,
            &plan,
            &source_features,
        )?
    } else {
        convert_standard(
            ffmpeg,
            input,
            output,
            settings,
            threads,
            &plan,
            &source_features,
        )?
    };
    let output_features = features::detect_photo_features(output)?;
    verify_feature_plan(&plan, &output_features)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jxl_distance_mapping() {
        let s = PhotoSettings {
            quality: 90,
            lossless: false,
            ..PhotoSettings::default()
        };
        assert!((jxl_distance(&s) - 1.0).abs() < 1e-6);
        let lossless = PhotoSettings {
            lossless: true,
            ..PhotoSettings::default()
        };
        assert_eq!(jxl_distance(&lossless), 0.0);
    }

    #[test]
    fn avif_crf_mapping_monotonic() {
        let high = PhotoSettings {
            quality: 95,
            ..PhotoSettings::default()
        };
        let low = PhotoSettings {
            quality: 50,
            ..PhotoSettings::default()
        };
        assert!(avif_crf(&high) < avif_crf(&low));
        assert_eq!(
            avif_crf(&PhotoSettings {
                lossless: true,
                ..PhotoSettings::default()
            }),
            0
        );
    }

    #[test]
    fn build_args_for_jxl_and_avif() {
        let s = PhotoSettings {
            codec: PhotoCodec::Jxl,
            quality: 90,
            effort: 7,
            ..PhotoSettings::default()
        };
        let args = build_photo_args(Path::new("in.jpg"), Path::new("out.jxl"), &s, 4).unwrap();
        assert!(args.windows(2).any(|w| w == ["-c:v", "libjxl"]));
        assert!(args.windows(2).any(|w| w == ["-effort", "7"]));
        assert!(args.windows(2).any(|w| w == ["-distance", "1.00"]));
        assert!(args.windows(2).any(|w| w == ["-threads", "4"]));
        assert_eq!(args.last().map(String::as_str), Some("out.jxl"));

        let s = PhotoSettings {
            codec: PhotoCodec::Avif,
            quality: 82,
            ..PhotoSettings::default()
        };
        let args = build_photo_args(Path::new("in.png"), Path::new("out.avif"), &s, 2).unwrap();
        assert!(args.windows(2).any(|w| w == ["-c:v", "libaom-av1"]));
        assert!(args.windows(2).any(|w| w == ["-frames:v", "1"]));
        assert!(args.windows(2).any(|w| w == ["-row-mt", "1"]));
    }

    #[test]
    fn resize_filter_and_metadata_flags() {
        let s = PhotoSettings {
            codec: PhotoCodec::Webp,
            resize: shrink_core::Resize {
                width: Some(1920),
                height: Some(1080),
            },
            strip_metadata: true,
            ..PhotoSettings::default()
        };
        let args = build_photo_args(Path::new("in.png"), Path::new("out.webp"), &s, 2).unwrap();
        assert!(
            args.iter()
                .any(|a| a.contains("scale=1920:1080:force_original_aspect_ratio=decrease"))
        );
        assert!(args.windows(2).any(|w| w == ["-map_metadata", "-1"]));
        let s2 = PhotoSettings {
            codec: PhotoCodec::Webp,
            strip_gps: true,
            ..PhotoSettings::default()
        };
        let args2 = build_photo_args(Path::new("in.png"), Path::new("out.webp"), &s2, 2).unwrap();
        assert!(args2.windows(2).any(|w| w == ["-map_metadata", "-1"]));
    }

    #[test]
    fn rejects_invalid_settings_and_heic() {
        let bad = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            lossless: true,
            ..PhotoSettings::default()
        };
        assert!(matches!(
            build_photo_args(Path::new("a.jpg"), Path::new("b.jpg"), &bad, 1),
            Err(ImageError::Validation(_))
        ));
        let heic = PhotoSettings {
            codec: PhotoCodec::Heic,
            ..PhotoSettings::default()
        };
        assert!(matches!(
            build_photo_args(Path::new("a.jpg"), Path::new("b.heic"), &heic, 1),
            Err(ImageError::Unsupported(_))
        ));
    }

    #[test]
    fn jpeg_quality_mapping() {
        let q = |quality| {
            jpeg_qscale(&PhotoSettings {
                quality,
                ..PhotoSettings::default()
            })
        };
        assert!(q(95) < q(50));
        assert!((2..=31).contains(&q(1)));
        assert!((2..=31).contains(&q(100)));
    }

    #[test]
    #[ignore = "требует host ffmpeg и слинкованных image-libs (шаг 12.2: native_decode)"]
    fn native_decode_avif_input_converts_to_webp() {
        let ffmpeg = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("native/host/bin/ffmpeg");
        let dir = tempfile::tempdir().unwrap();
        let avif = dir.path().join("in.avif");
        let status = std::process::Command::new(&ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=40x30:rate=1",
                "-frames:v",
                "1",
                "-c:v",
                "libaom-av1",
                "-crf",
                "30",
                "-b:v",
                "0",
                "-cpu-used",
                "8",
                "-row-mt",
                "1",
                "-pix_fmt",
                "yuv420p",
                "-f",
                "avif",
                avif.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "не удалось создать AVIF-фикстуру");
        let out = dir.path().join("out.webp");
        let settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            quality: 85,
            ..PhotoSettings::default()
        };
        let result = convert_photo(&ffmpeg, &avif, &out, &settings, 2).unwrap();
        assert_eq!(result.codec, PhotoCodec::Webp);
        assert!(result.bytes > 0);
        assert!(out.exists());
    }

    #[test]
    #[ignore = "требует слинкованных image-libs (шаг 12.2: native_decode)"]
    fn native_decode_invalid_heic_is_typed_error() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("bad.heic");
        std::fs::write(&input, b"this is not a valid heic").unwrap();
        let settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            ..PhotoSettings::default()
        };
        let err = convert_photo(
            Path::new("/nonexistent/ffmpeg"),
            &input,
            &dir.path().join("out.webp"),
            &settings,
            1,
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                ImageError::Unsupported(_) | ImageError::NativeDecode(_)
            ),
            "ожидалась типизированная ошибка, получено: {err:?}"
        );
    }

    // --- Шаг 13: фикстуры и тесты сохранения дополнений фото ---

    fn fixture_ffmpeg() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("native/host/bin/ffmpeg")
    }

    fn fixture_ffprobe() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join("native/host/bin/ffprobe")
    }

    fn run_tool(tool: &Path, args: &[&str]) {
        let status = std::process::Command::new(tool)
            .args(args)
            .status()
            .unwrap_or_else(|error| panic!("не удалось запустить {}: {error}", tool.display()));
        assert!(status.success(), "{} завершился с ошибкой", tool.display());
    }

    fn run_ffmpeg(args: &[&str]) {
        run_tool(&fixture_ffmpeg(), args);
    }

    fn ffprobe_field(file: &Path, field: &str) -> String {
        let output = std::process::Command::new(fixture_ffprobe())
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                &format!("stream={field}"),
                "-of",
                "default=nw=1:nk=1",
            ])
            .arg(file)
            .output()
            .unwrap();
        assert!(output.status.success(), "ffprobe завершился с ошибкой");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    fn app_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut seg = vec![0xFF, marker];
        let len = (payload.len() + 2) as u16;
        seg.extend_from_slice(&len.to_be_bytes());
        seg.extend_from_slice(payload);
        seg
    }

    fn inject_jpeg_segments(base: &[u8], segments: &[Vec<u8>]) -> Vec<u8> {
        assert!(base.len() > 2 && base[0] == 0xFF && base[1] == 0xD8);
        let mut out = base[..2].to_vec();
        for segment in segments {
            out.extend_from_slice(segment);
        }
        out.extend_from_slice(&base[2..]);
        out
    }

    /// Валидный минимальный EXIF (little-endian TIFF) с опциональным GPSInfo в IFD0.
    fn valid_exif(with_gps: bool) -> Vec<u8> {
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II*\0");
        tiff.extend_from_slice(&8u32.to_le_bytes());
        if with_gps {
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&0x8825u16.to_le_bytes());
            tiff.extend_from_slice(&4u16.to_le_bytes());
            tiff.extend_from_slice(&1u32.to_le_bytes());
            tiff.extend_from_slice(&26u32.to_le_bytes());
            tiff.extend_from_slice(&0u32.to_le_bytes());
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&2u16.to_le_bytes());
            tiff.extend_from_slice(&2u32.to_le_bytes());
            tiff.extend_from_slice(b"N\0\0\0");
            tiff.extend_from_slice(&0u32.to_le_bytes());
        } else {
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&0x010Eu16.to_le_bytes());
            tiff.extend_from_slice(&2u16.to_le_bytes());
            tiff.extend_from_slice(&2u32.to_le_bytes());
            tiff.extend_from_slice(b"x\0\0\0");
            tiff.extend_from_slice(&0u32.to_le_bytes());
        }
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend_from_slice(&tiff);
        exif
    }

    fn xmp_payload(text: &str) -> Vec<u8> {
        let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        payload.extend_from_slice(text.as_bytes());
        payload
    }

    fn make_jpeg(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=1",
            "-frames:v",
            "1",
            path.to_str().unwrap(),
        ]);
        path
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe и слинкованных image-libs (шаг 13: feature_preservation)"]
    fn feature_preservation_metadata_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let base = make_jpeg(dir.path(), "base.jpg");
        let icc = app_segment(0xE2, b"ICC_PROFILE\0\x01\x01fake-icc-profile");
        let xmp = app_segment(
            0xE1,
            &xmp_payload("<x:xmpmeta><rdf:Description dc:title=\"shrink\"/></x:xmpmeta>"),
        );
        let exif = app_segment(0xE1, &valid_exif(true));
        let source_bytes = inject_jpeg_segments(&std::fs::read(&base).unwrap(), &[exif, xmp, icc]);
        let source = dir.path().join("metadata-source.jpg");
        std::fs::write(&source, &source_bytes).unwrap();

        let source_features = features::detect_photo_features(&source).unwrap();
        for feature in [
            FeatureId::IccProfile,
            FeatureId::ExifXmp,
            FeatureId::GpsLocation,
        ] {
            assert!(source_features.contains(&feature), "источник: {feature:?}");
        }

        let ffmpeg = fixture_ffmpeg();
        let settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            quality: 85,
            ..PhotoSettings::default()
        };
        let out = dir.path().join("out-preserve.jpg");
        convert_photo(&ffmpeg, &source, &out, &settings, 1).unwrap();
        let preserved = features::detect_photo_features(&out).unwrap();
        assert!(preserved.contains(&FeatureId::IccProfile));
        assert!(preserved.contains(&FeatureId::ExifXmp));
        assert!(preserved.contains(&FeatureId::GpsLocation));

        // strip_gps: GPS-тег удаляется из IFD0, остальные EXIF/ICC сохраняются.
        let no_gps = dir.path().join("out-no-gps.jpg");
        let settings_no_gps = PhotoSettings {
            strip_gps: true,
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &no_gps, &settings_no_gps, 1).unwrap();
        let gps_removed = features::detect_photo_features(&no_gps).unwrap();
        assert!(!gps_removed.contains(&FeatureId::GpsLocation));
        assert!(gps_removed.contains(&FeatureId::ExifXmp));
        assert!(gps_removed.contains(&FeatureId::IccProfile));

        // strip_metadata: удаляются ICC/EXIF/XMP/GPS, post-probe это подтверждает.
        let stripped = dir.path().join("out-stripped.jpg");
        let settings_strip = PhotoSettings {
            strip_metadata: true,
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &stripped, &settings_strip, 1).unwrap();
        let empty = features::detect_photo_features(&stripped).unwrap();
        for feature in [
            FeatureId::IccProfile,
            FeatureId::ExifXmp,
            FeatureId::GpsLocation,
        ] {
            assert!(!empty.contains(&feature), "после strip: {feature:?}");
        }

        // Явная политика Remove только для ICC: ICC исчезает, EXIF/GPS остаются.
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::IccProfile, shrink_core::FeaturePolicy::Remove);
        let no_icc = dir.path().join("out-no-icc.jpg");
        let settings_no_icc = PhotoSettings {
            feature_policies: policies,
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &no_icc, &settings_no_icc, 1).unwrap();
        let icc_removed = features::detect_photo_features(&no_icc).unwrap();
        assert!(!icc_removed.contains(&FeatureId::IccProfile));
        assert!(icc_removed.contains(&FeatureId::ExifXmp));
        assert!(icc_removed.contains(&FeatureId::GpsLocation));
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe и слинкованных image-libs (шаг 13: feature_preservation)"]
    fn feature_preservation_motion_photo_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let base = make_jpeg(dir.path(), "base.jpg");
        let mp4 = dir.path().join("embedded.mp4");
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=32x24:rate=5:duration=0.4",
            "-c:v",
            "mpeg4",
            "-q:v",
            "10",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            mp4.to_str().unwrap(),
        ]);
        let video = std::fs::read(&mp4).unwrap();
        let xmp_text = format!(
            "<x:xmpmeta><rdf:Description GCamera:MicroVideo=\"1\" GCamera:MicroVideoOffset=\"{}\"/></x:xmpmeta>",
            video.len()
        );
        let mut bytes = inject_jpeg_segments(
            &std::fs::read(&base).unwrap(),
            &[app_segment(0xE1, &xmp_payload(&xmp_text))],
        );
        bytes.extend_from_slice(&video);
        let source = dir.path().join("motion-source.jpg");
        std::fs::write(&source, &bytes).unwrap();
        let source_features = features::detect_photo_features(&source).unwrap();
        assert!(source_features.contains(&FeatureId::MotionPhoto));
        assert!(source_features.contains(&FeatureId::ExifXmp));

        let ffmpeg = fixture_ffmpeg();
        let settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            quality: 85,
            ..PhotoSettings::default()
        };
        let out = dir.path().join("out-motion.jpg");
        let result = convert_photo(&ffmpeg, &source, &out, &settings, 1).unwrap();
        assert!(result.bytes > 0);
        let out_bytes = std::fs::read(&out).unwrap();
        let trailer = features::motion_trailer(&out_bytes).expect("встроенное видео сохранено");
        assert_eq!(trailer, video.as_slice());
        let out_features = features::detect_photo_features(&out).unwrap();
        assert!(out_features.contains(&FeatureId::MotionPhoto));
        assert!(out_features.contains(&FeatureId::ExifXmp));

        // Motion Photo в WebP несовместим: Preserve блокируется планом.
        let webp = dir.path().join("out.webp");
        let webp_settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            ..PhotoSettings::default()
        };
        let err = convert_photo(&ffmpeg, &source, &webp, &webp_settings, 1).unwrap_err();
        assert!(
            matches!(err, ImageError::FeatureBlocked(_)),
            "ожидалась блокировка, получено: {err:?}"
        );
        assert!(!webp.exists());

        // Remove Motion Photo + strip_metadata: движок конвертирует без видео/XMP.
        let removed = dir.path().join("out-removed.webp");
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::MotionPhoto, shrink_core::FeaturePolicy::Remove);
        let removed_settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            strip_metadata: true,
            feature_policies: policies,
            ..PhotoSettings::default()
        };
        convert_photo(&ffmpeg, &source, &removed, &removed_settings, 1).unwrap();
        let removed_features = features::detect_photo_features(&removed).unwrap();
        assert!(!removed_features.contains(&FeatureId::MotionPhoto));
        assert!(!removed_features.contains(&FeatureId::ExifXmp));

        // Нельзя удалить XMP, сохраняя Motion Photo: типизированный Unsupported.
        let conflict = dir.path().join("out-conflict.jpg");
        let conflict_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            strip_metadata: true,
            ..PhotoSettings::default()
        };
        let err = convert_photo(&ffmpeg, &source, &conflict, &conflict_settings, 1).unwrap_err();
        assert!(
            matches!(err, ImageError::Unsupported(_)),
            "ожидалась типизированная ошибка, получено: {err:?}"
        );
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe и слинкованных image-libs (шаг 13: feature_preservation)"]
    fn feature_preservation_ultrahdr_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let base = make_jpeg(dir.path(), "base.jpg");
        let gainmap = dir.path().join("gainmap.jpg");
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=1",
            "-frames:v",
            "1",
            "-vf",
            "hue=h=90",
            gainmap.to_str().unwrap(),
        ]);
        let metadata = shrink_native::GainMapMetadata {
            max_content_boost: [3.0, 3.0, 3.0],
            min_content_boost: [1.0625, 1.0625, 1.0625],
            gamma: [1.0, 1.0, 1.0],
            offset_sdr: [0.015_625, 0.015_625, 0.015_625],
            offset_hdr: [0.015_625, 0.015_625, 0.015_625],
            hdr_capacity_min: 1.0,
            hdr_capacity_max: 3.0,
            use_base_cg: true,
        };
        let source = dir.path().join("ultra-source.jpg");
        shrink_native::ultrahdr_encode_jpeg(&base, &gainmap, &metadata, &source).unwrap();
        // Добавляем XMP с hdrgm (как у Android Ultra HDR):
        // libultrahdr пишет ISO 21496-1 + MPF, а XMP является частью метаданных.
        let encoded = std::fs::read(&source).unwrap();
        let hdr_xmp = app_segment(
            0xE1,
            &xmp_payload(
                "<x:xmpmeta><rdf:Description hdrgm:Version=\"1.0\" hdrgm:Gamma=\"1.0\"/></x:xmpmeta>",
            ),
        );
        let with_xmp = inject_jpeg_segments(&encoded, &[hdr_xmp]);
        std::fs::write(&source, with_xmp).unwrap();
        let source_features = features::detect_photo_features(&source).unwrap();
        assert!(
            source_features.contains(&FeatureId::UltraHdrGainmap),
            "источник Ultra HDR не распознан: {source_features:?}"
        );
        assert!(source_features.contains(&FeatureId::ExifXmp));
        assert!(source_features.contains(&FeatureId::IccProfile));
        assert!(shrink_native::probe_path(&source).unwrap().ultra_hdr);

        let ffmpeg = fixture_ffmpeg();
        let settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            quality: 80,
            ..PhotoSettings::default()
        };
        let out = dir.path().join("out-ultra.jpg");
        let result = convert_photo(&ffmpeg, &source, &out, &settings, 1).unwrap();
        assert_eq!(result.codec, PhotoCodec::Jpeg);
        assert!(result.bytes > 0);
        let out_features = features::detect_photo_features(&out).unwrap();
        assert!(
            out_features.contains(&FeatureId::UltraHdrGainmap),
            "результат потерял Ultra HDR: {out_features:?}"
        );
        assert!(
            shrink_native::probe_path(&out).unwrap().ultra_hdr,
            "libultrahdr не подтвердил Ultra HDR в результате"
        );

        // Ресайз: base и gain map масштабируются согласованно.
        let resized = dir.path().join("out-ultra-resized.jpg");
        let resized_settings = PhotoSettings {
            resize: shrink_core::Resize {
                width: Some(32),
                height: Some(24),
            },
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &resized, &resized_settings, 1).unwrap();
        assert!(shrink_native::probe_path(&resized).unwrap().ultra_hdr);
        assert_eq!(ffprobe_field(&resized, "width"), "32");
        assert_eq!(ffprobe_field(&resized, "height"), "24");

        // Ultra HDR в WebP несовместим → блокировка Preserve.
        let webp = dir.path().join("out.webp");
        let webp_settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            ..PhotoSettings::default()
        };
        let err = convert_photo(&ffmpeg, &source, &webp, &webp_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::FeatureBlocked(_)), "{err:?}");
        // G5.3: gain map → AVIF честно Incompatible в матрице, Preserve блокируется
        // до запуска (FeatureBlocked), а не доходит до runtime Unsupported.
        let avif = dir.path().join("out.avif");
        let avif_settings = PhotoSettings {
            codec: PhotoCodec::Avif,
            ..PhotoSettings::default()
        };
        let err = convert_photo(&ffmpeg, &source, &avif, &avif_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::FeatureBlocked(_)), "{err:?}");
        assert!(!avif.exists());

        // Удалить XMP, сохраняя gain map, нельзя.
        let conflict = dir.path().join("out-conflict.jpg");
        let conflict_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            strip_metadata: true,
            ..settings.clone()
        };
        let err = convert_photo(&ffmpeg, &source, &conflict, &conflict_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::Unsupported(_)), "{err:?}");

        // Remove ICC при сохранении gain map возможен: ICC не является частью ISO/MPF.
        let no_icc = dir.path().join("out-no-icc.jpg");
        let mut icc_policies = std::collections::BTreeMap::new();
        icc_policies.insert(FeatureId::IccProfile, shrink_core::FeaturePolicy::Remove);
        let no_icc_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            feature_policies: icc_policies,
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &no_icc, &no_icc_settings, 1).unwrap();
        let no_icc_features = features::detect_photo_features(&no_icc).unwrap();
        assert!(!no_icc_features.contains(&FeatureId::IccProfile));
        assert!(no_icc_features.contains(&FeatureId::UltraHdrGainmap));
        assert!(shrink_native::probe_path(&no_icc).unwrap().ultra_hdr);

        // Remove gain map + strip_metadata → обычный JPEG без Ultra HDR/метаданных.
        let plain = dir.path().join("out-plain.jpg");
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(
            FeatureId::UltraHdrGainmap,
            shrink_core::FeaturePolicy::Remove,
        );
        let plain_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            strip_metadata: true,
            feature_policies: policies,
            ..settings.clone()
        };
        convert_photo(&ffmpeg, &source, &plain, &plain_settings, 1).unwrap();
        let plain_features = features::detect_photo_features(&plain).unwrap();
        assert!(!plain_features.contains(&FeatureId::UltraHdrGainmap));
        assert!(!plain_features.contains(&FeatureId::ExifXmp));
        assert!(!shrink_native::probe_path(&plain).unwrap().ultra_hdr);
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe и слинкованных image-libs (шаг 13: feature_preservation)"]
    fn feature_preservation_animations_gif_apng_webp() {
        let dir = tempfile::tempdir().unwrap();
        let gif = dir.path().join("anim.gif");
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=5:duration=1",
            "-frames:v",
            "5",
            "-c:v",
            "gif",
            gif.to_str().unwrap(),
        ]);
        let gif_bytes = std::fs::read(&gif).unwrap();
        assert!(animation::gif_frame_count(&gif_bytes) > 1);
        assert!(
            features::detect_photo_features(&gif)
                .unwrap()
                .contains(&FeatureId::AnimatedImage)
        );

        let ffmpeg = fixture_ffmpeg();
        let gif_settings = PhotoSettings {
            codec: PhotoCodec::Gif,
            ..PhotoSettings::default()
        };
        let out_gif = dir.path().join("out.gif");
        convert_photo(&ffmpeg, &gif, &out_gif, &gif_settings, 1).unwrap();
        let out_gif_bytes = std::fs::read(&out_gif).unwrap();
        assert!(animation::gif_frame_count(&out_gif_bytes) > 1);
        assert!(
            features::detect_photo_features(&out_gif)
                .unwrap()
                .contains(&FeatureId::AnimatedImage)
        );

        let webp_settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            ..PhotoSettings::default()
        };
        let out_webp = dir.path().join("out-anim.webp");
        convert_photo(&ffmpeg, &gif, &out_webp, &webp_settings, 1).unwrap();
        let out_webp_bytes = std::fs::read(&out_webp).unwrap();
        assert!(
            animation::webp_frame_count(&out_webp_bytes) > 1,
            "WebP-результат должен быть анимированным"
        );
        assert!(
            features::detect_photo_features(&out_webp)
                .unwrap()
                .contains(&FeatureId::AnimatedImage)
        );

        // GIF → JPEG: анимация несовместима с JPEG → Preserve блокируется.
        let jpeg_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            ..PhotoSettings::default()
        };
        let out_jpeg = dir.path().join("out.jpg");
        let err = convert_photo(&ffmpeg, &gif, &out_jpeg, &jpeg_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::FeatureBlocked(_)), "{err:?}");
        assert!(!out_jpeg.exists());

        // Remove анимации → первый кадр в JPEG, post-probe подтверждает отсутствие.
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::AnimatedImage, shrink_core::FeaturePolicy::Remove);
        // GIF-энкодер помечает прозрачный индекс — для JPEG его тоже нужно убрать.
        policies.insert(FeatureId::AlphaChannel, shrink_core::FeaturePolicy::Remove);
        let jpeg_settings_remove = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            feature_policies: policies.clone(),
            ..PhotoSettings::default()
        };
        convert_photo(&ffmpeg, &gif, &out_jpeg, &jpeg_settings_remove, 1).unwrap();
        let jpeg_features = features::detect_photo_features(&out_jpeg).unwrap();
        assert!(!jpeg_features.contains(&FeatureId::AnimatedImage));
        assert_eq!(ffprobe_field(&out_jpeg, "width"), "64");

        // APNG → APNG (PNG-кодек переключается на apng-энкодер при Preserve).
        let apng = dir.path().join("anim.png");
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=5:duration=1",
            "-frames:v",
            "5",
            "-c:v",
            "apng",
            "-plays",
            "0",
            "-f",
            "apng",
            apng.to_str().unwrap(),
        ]);
        let apng_features = features::detect_photo_features(&apng).unwrap();
        assert!(apng_features.contains(&FeatureId::AnimatedImage));
        let png_settings = PhotoSettings {
            codec: PhotoCodec::Png,
            ..PhotoSettings::default()
        };
        let out_apng = dir.path().join("out-anim.png");
        convert_photo(&ffmpeg, &apng, &out_apng, &png_settings, 1).unwrap();
        let out_apng_features = features::detect_photo_features(&out_apng).unwrap();
        assert!(
            out_apng_features.contains(&FeatureId::AnimatedImage),
            "APNG-результат потерял анимацию: {out_apng_features:?}"
        );
        assert!(animation::png_is_animated(
            &std::fs::read(&out_apng).unwrap()
        ));

        // G5.3: анимированный AVIF → Incompatible в матрице, Preserve блокируется
        // планом (FeatureBlocked) до запуска.
        let avif_settings = PhotoSettings {
            codec: PhotoCodec::Avif,
            feature_policies: std::collections::BTreeMap::new(),
            ..PhotoSettings::default()
        };
        let out_avif = dir.path().join("out-anim.avif");
        let err = convert_photo(&ffmpeg, &apng, &out_avif, &avif_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::FeatureBlocked(_)), "{err:?}");
        assert!(!out_avif.exists());
    }

    #[test]
    #[ignore = "требует host ffmpeg/ffprobe и слинкованных image-libs (шаг 13: feature_preservation)"]
    fn feature_preservation_alpha_png_webp_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("alpha.png");
        run_ffmpeg(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=red@0.5:s=32x24:r=1,format=rgba",
            "-frames:v",
            "1",
            "-c:v",
            "png",
            source.to_str().unwrap(),
        ]);
        assert!(
            features::detect_photo_features(&source)
                .unwrap()
                .contains(&FeatureId::AlphaChannel)
        );

        let ffmpeg = fixture_ffmpeg();
        let webp_settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            quality: 85,
            ..PhotoSettings::default()
        };
        let out_webp = dir.path().join("out-alpha.webp");
        convert_photo(&ffmpeg, &source, &out_webp, &webp_settings, 1).unwrap();
        let webp_features = features::detect_photo_features(&out_webp).unwrap();
        assert!(
            webp_features.contains(&FeatureId::AlphaChannel),
            "WebP потерял альфа-канал: {webp_features:?}"
        );

        // PNG с альфой → JPEG: альфа несовместима → Preserve блокируется.
        let jpeg_settings = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            ..PhotoSettings::default()
        };
        let out_jpeg = dir.path().join("out-alpha.jpg");
        let err = convert_photo(&ffmpeg, &source, &out_jpeg, &jpeg_settings, 1).unwrap_err();
        assert!(matches!(err, ImageError::FeatureBlocked(_)), "{err:?}");
        assert!(!out_jpeg.exists());

        // Remove альфы → JPEG без альфа-канала.
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::AlphaChannel, shrink_core::FeaturePolicy::Remove);
        let jpeg_settings_remove = PhotoSettings {
            codec: PhotoCodec::Jpeg,
            feature_policies: policies,
            ..PhotoSettings::default()
        };
        convert_photo(&ffmpeg, &source, &out_jpeg, &jpeg_settings_remove, 1).unwrap();
        let jpeg_features = features::detect_photo_features(&out_jpeg).unwrap();
        assert!(!jpeg_features.contains(&FeatureId::AlphaChannel));
    }
}
