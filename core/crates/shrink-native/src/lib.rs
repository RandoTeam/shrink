//! Безопасные обёртки над статическими image-библиотеками:
//! `libheif`, `libde265`, `libavif`, `libultrahdr`, `LibRaw`, `libaom`.
//!
//! Линковка выполняется в `build.rs` (см. комментарий там). Весь `unsafe` в крейте
//! ограничен вызовами стабильного C API этих библиотек; каждый блок помечен
//! `// SAFETY:` и покрыт тестом. Крейт сознательно не наследует `workspace.lints`
//! (в workspace `unsafe_code = "forbid"`, а внешние C-вызовы без `unsafe` невозможны).
#![deny(unsafe_op_in_unsafe_fn)]

use std::fmt;
use std::path::Path;

/// Версии слинкованных нативных библиотек.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedImageLibs {
    pub libheif: String,
    pub libde265: String,
    pub libavif: String,
    pub libraw: String,
    pub libaom: String,
    /// Удалось ли создать и освободить энкодер libultrahdr (проверка линковки API).
    pub ultrahdr_encoder_ok: bool,
}

/// Формат входного фото, определённый по расширению/обработчику.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFileFormat {
    Jpeg,
    Avif,
    Heif,
    Raw,
    Unknown,
}

impl ImageFileFormat {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Avif => "avif",
            Self::Heif => "heic/heif",
            Self::Raw => "raw",
            Self::Unknown => "unknown",
        }
    }
}

/// Результат probe файла (размеры/Ultra HDR/декодируемость).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageProbeInfo {
    pub format: ImageFileFormat,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub ultra_hdr: bool,
    pub decodable: bool,
}

/// Подробности контейнера HEIF/AVIF для probe дополнений (шаг 29):
/// альфа-канал, битность, ICC, EXIF/XMP-блоки, вспомогательные изображения.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeifProbeDetails {
    pub width: u32,
    pub height: u32,
    pub alpha: bool,
    pub luma_bits_per_pixel: Option<u8>,
    pub has_raw_color_profile: bool,
    pub exif_blocks: Vec<Vec<u8>>,
    pub xmp_blocks: Vec<Vec<u8>>,
    pub metadata_blocks: u32,
    pub auxiliary_images: u32,
    pub top_level_images: u32,
}

/// Результат декодирования в промежуточный PAM-файл (RGB/RGBA 8-бит).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImageInfo {
    pub format: ImageFileFormat,
    pub width: u32,
    pub height: u32,
    pub bytes_written: u64,
    pub rgba: bool,
}

/// Метаданные gain map Ultra HDR (libultrahdr, шаг 13).
#[derive(Debug, Clone, PartialEq)]
pub struct GainMapMetadata {
    pub max_content_boost: [f32; 3],
    pub min_content_boost: [f32; 3],
    pub gamma: [f32; 3],
    pub offset_sdr: [f32; 3],
    pub offset_hdr: [f32; 3],
    pub hdr_capacity_min: f32,
    pub hdr_capacity_max: f32,
    pub use_base_cg: bool,
}

/// Сжатые компоненты Ultra HDR JPEG: базовый слой, gain map и метаданные.
#[derive(Debug, Clone, PartialEq)]
pub struct UltraHdrComponents {
    pub base_jpeg: Vec<u8>,
    pub gainmap_jpeg: Vec<u8>,
    pub metadata: GainMapMetadata,
    pub width: u32,
    pub height: u32,
    pub gainmap_width: u32,
    pub gainmap_height: u32,
}

/// Типизированные ошибки нативных обёрток (без паник на недоверенных файлах).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeImageError {
    Unsupported(String),
    InvalidInput(String),
    Io(String),
    TooLarge(String),
    Decode(String),
}

impl fmt::Display for NativeImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(msg) => write!(f, "не поддерживается: {msg}"),
            Self::InvalidInput(msg) => write!(f, "некорректный вход: {msg}"),
            Self::Io(msg) => write!(f, "ошибка ввода-вывода: {msg}"),
            Self::TooLarge(msg) => write!(f, "превышен лимит: {msg}"),
            Self::Decode(msg) => write!(f, "ошибка декодирования: {msg}"),
        }
    }
}

impl std::error::Error for NativeImageError {}

/// Слинкованы ли нативные image-библиотеки в текущую сборку.
#[must_use]
pub fn linked() -> bool {
    cfg!(has_image_libs)
}

/// Формат файла по расширению (нижний регистр). AVIF/HEIF/Raw обрабатываются
/// нативными библиотеками; JPEG/PNG/WebP и остальные — FFmpeg-путём.
#[must_use]
pub fn detect_format(path: &Path) -> ImageFileFormat {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let by_extension = match ext.as_str() {
        "jpg" | "jpeg" | "jpe" => ImageFileFormat::Jpeg,
        "avif" | "avifs" => ImageFileFormat::Avif,
        "heic" | "heif" | "hif" => ImageFileFormat::Heif,
        "dng" | "cr2" | "cr3" | "crw" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "raf" | "orf"
        | "rw2" | "pef" | "srw" | "3fr" | "erf" | "kdc" | "mrw" | "x3f" | "iiq" | "raw" => {
            ImageFileFormat::Raw
        }
        _ => ImageFileFormat::Unknown,
    };
    if by_extension != ImageFileFormat::Unknown {
        return by_extension;
    }
    sniff_format(path)
}

/// Определяет формат по сигнатуре (для путей без расширения, например `/proc/self/fd/N`).
fn sniff_format(path: &Path) -> ImageFileFormat {
    use std::io::Read;
    let mut head = [0u8; 64];
    let Ok(mut file) = std::fs::File::open(path) else {
        return ImageFileFormat::Unknown;
    };
    let Ok(read) = file.read(&mut head) else {
        return ImageFileFormat::Unknown;
    };
    let data = &head[..read];
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0xD8 {
        return ImageFileFormat::Jpeg;
    }
    if data.starts_with(b"FUJIFILMCCD-RAW") {
        return ImageFileFormat::Raw;
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let end = size.min(data.len());
        let mut brands: Vec<&[u8]> = Vec::new();
        if end >= 12 {
            brands.push(&data[8..12]);
            let mut pos = 16usize;
            while pos + 4 <= end {
                brands.push(&data[pos..pos + 4]);
                pos += 4;
            }
        }
        if brands
            .iter()
            .any(|brand| *brand == b"crx " || *brand == b"crx")
        {
            return ImageFileFormat::Raw;
        }
        if brands
            .iter()
            .any(|brand| *brand == b"avif" || *brand == b"avis")
        {
            return ImageFileFormat::Avif;
        }
        if brands.iter().any(|brand| {
            matches!(
                *brand,
                b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"heim" | b"heis"
            )
        }) {
            return ImageFileFormat::Heif;
        }
    }
    if data.starts_with(b"II*\0")
        && data.len() >= 10
        && (data.get(8..10) == Some(b"CR") || data.get(8..10) == Some(b"CR"))
    {
        return ImageFileFormat::Raw;
    }
    ImageFileFormat::Unknown
}

/// Нужно ли декодировать вход нативными библиотеками до FFmpeg-конвейера
/// (RAW и HEIC/HEIF; AVIF/JPEG/PNG/WebP FFmpeg читает сам).
#[must_use]
pub fn needs_native_decode(path: &Path) -> bool {
    matches!(
        detect_format(path),
        ImageFileFormat::Raw | ImageFileFormat::Heif
    )
}

#[cfg(has_image_libs)]
mod imp {
    use std::ffi::{CStr, CString};
    use std::fs::File;
    use std::io::{BufWriter, Read, Write};
    use std::os::raw::{c_char, c_int, c_uint, c_void};
    use std::path::Path;

    use super::{
        DecodedImageInfo, GainMapMetadata, HeifProbeDetails, ImageFileFormat, ImageProbeInfo,
        LinkedImageLibs, NativeImageError, UltraHdrComponents,
    };

    #[repr(C)]
    struct HeifError {
        code: c_int,
        subcode: c_int,
        message: *const c_char,
    }

    #[repr(C)]
    struct UhdrErrorInfo {
        error_code: c_int,
        has_detail: c_int,
        detail: [c_char; 256],
    }

    #[repr(C)]
    struct UhdrCompressedImage {
        data: *mut c_void,
        data_sz: usize,
        capacity: usize,
        cg: c_int,
        ct: c_int,
        range: c_int,
    }

    #[repr(C)]
    struct UhdrMemBlock {
        data: *mut c_void,
        data_sz: usize,
        capacity: usize,
    }

    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    struct UhdrGainMapMetadata {
        max_content_boost: [f32; 3],
        min_content_boost: [f32; 3],
        gamma: [f32; 3],
        offset_sdr: [f32; 3],
        offset_hdr: [f32; 3],
        hdr_capacity_min: f32,
        hdr_capacity_max: f32,
        use_base_cg: c_int,
    }

    /// Заголовок `libraw_processed_image_t` (данные идут сразу после, со смещения 16).
    #[repr(C)]
    struct RawProcessedHeader {
        image_type: c_int,
        height: u16,
        width: u16,
        colors: u16,
        bits: u16,
        data_size: c_uint,
    }

    unsafe extern "C" {
        fn heif_get_version() -> *const c_char;
        fn de265_get_version() -> *const c_char;
        fn avifVersion() -> *const c_char;
        fn libraw_version() -> *const c_char;
        fn aom_codec_version_str() -> *const c_char;
        fn uhdr_create_encoder() -> *mut c_void;
        fn uhdr_release_encoder(encoder: *mut c_void);
        fn is_uhdr_image(data: *mut c_void, size: c_int) -> c_int;
        fn uhdr_create_decoder() -> *mut c_void;
        fn uhdr_release_decoder(decoder: *mut c_void);
        fn uhdr_dec_set_image(decoder: *mut c_void, img: *mut UhdrCompressedImage)
        -> UhdrErrorInfo;
        fn uhdr_dec_probe(decoder: *mut c_void) -> UhdrErrorInfo;
        fn uhdr_dec_get_image_width(decoder: *mut c_void) -> c_int;
        fn uhdr_dec_get_image_height(decoder: *mut c_void) -> c_int;
        fn uhdr_dec_get_gainmap_width(decoder: *mut c_void) -> c_int;
        fn uhdr_dec_get_gainmap_height(decoder: *mut c_void) -> c_int;
        fn uhdr_dec_get_base_image(decoder: *mut c_void) -> *const UhdrMemBlock;
        fn uhdr_dec_get_gainmap_image(decoder: *mut c_void) -> *const UhdrMemBlock;
        fn uhdr_dec_get_gainmap_metadata(decoder: *mut c_void) -> *const UhdrGainMapMetadata;
        fn uhdr_enc_set_compressed_image(
            encoder: *mut c_void,
            img: *mut UhdrCompressedImage,
            intent: c_int,
        ) -> UhdrErrorInfo;
        fn uhdr_enc_set_gainmap_image(
            encoder: *mut c_void,
            img: *mut UhdrCompressedImage,
            metadata: *mut UhdrGainMapMetadata,
        ) -> UhdrErrorInfo;
        fn uhdr_encode(encoder: *mut c_void) -> UhdrErrorInfo;
        fn uhdr_get_encoded_stream(encoder: *mut c_void) -> *const UhdrCompressedImage;

        fn heif_context_alloc() -> *mut c_void;
        fn heif_context_free(ctx: *mut c_void);
        fn heif_context_read_from_file(
            ctx: *mut c_void,
            filename: *const c_char,
            id: *mut c_void,
        ) -> HeifError;
        fn heif_context_get_number_of_top_level_images(ctx: *mut c_void) -> c_int;
        fn heif_context_get_primary_image_handle(
            ctx: *mut c_void,
            out_handle: *mut *mut c_void,
        ) -> HeifError;
        fn heif_image_handle_get_width(handle: *const c_void) -> c_int;
        fn heif_image_handle_get_height(handle: *const c_void) -> c_int;
        fn heif_image_handle_has_alpha_channel(handle: *const c_void) -> c_int;
        fn heif_image_handle_get_luma_bits_per_pixel(handle: *const c_void) -> c_int;
        fn heif_image_handle_get_raw_color_profile_size(handle: *const c_void) -> usize;
        fn heif_image_handle_get_number_of_metadata_blocks(
            handle: *const c_void,
            type_filter: *const c_char,
        ) -> c_int;
        fn heif_image_handle_get_list_of_metadata_block_IDs(
            handle: *const c_void,
            type_filter: *const c_char,
            ids: *mut u32,
            count: c_int,
        ) -> c_int;
        fn heif_image_handle_get_metadata_type(handle: *const c_void, id: u32) -> *const c_char;
        fn heif_image_handle_get_metadata_content_type(
            handle: *const c_void,
            id: u32,
        ) -> *const c_char;
        fn heif_image_handle_get_metadata_size(handle: *const c_void, id: u32) -> usize;
        fn heif_image_handle_get_metadata(
            handle: *const c_void,
            id: u32,
            out_data: *mut c_void,
        ) -> HeifError;
        fn heif_image_handle_get_number_of_auxiliary_images(
            handle: *const c_void,
            aux_filter: c_int,
        ) -> c_int;
        fn heif_image_handle_release(handle: *const c_void);
        fn heif_decode_image(
            handle: *const c_void,
            out_img: *mut *mut c_void,
            colorspace: c_int,
            chroma: c_int,
            options: *mut c_void,
        ) -> HeifError;
        fn heif_image_get_width(img: *const c_void, channel: c_int) -> c_int;
        fn heif_image_get_height(img: *const c_void, channel: c_int) -> c_int;
        fn heif_image_get_plane_readonly(
            img: *const c_void,
            channel: c_int,
            out_stride: *mut c_int,
        ) -> *const u8;
        fn heif_image_release(img: *const c_void);

        fn libraw_init(flags: c_uint) -> *mut c_void;
        fn libraw_close(lr: *mut c_void);
        fn libraw_open_file(lr: *mut c_void, filename: *const c_char) -> c_int;
        fn libraw_unpack(lr: *mut c_void) -> c_int;
        fn libraw_dcraw_process(lr: *mut c_void) -> c_int;
        fn libraw_dcraw_make_mem_image(
            lr: *mut c_void,
            errc: *mut c_int,
        ) -> *mut RawProcessedHeader;
        fn libraw_dcraw_clear_mem(img: *mut RawProcessedHeader);
        fn libraw_get_iwidth(lr: *mut c_void) -> c_int;
        fn libraw_get_iheight(lr: *mut c_void) -> c_int;
        fn libraw_strerror(code: c_int) -> *const c_char;
    }

    fn version_string(ptr: *const c_char) -> String {
        if ptr.is_null() {
            return "unknown".to_owned();
        }
        // SAFETY: библиотеки возвращают указатели на статические NUL-терминированные
        // строки версий, живущие всё время работы процесса; null проверен выше.
        let value = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
        value.into_owned()
    }

    fn c_string(ptr: *const c_char) -> String {
        if ptr.is_null() {
            return String::new();
        }
        // SAFETY: C-библиотека возвращает валидную NUL-терминированную строку
        // (сообщение об ошибке/имя), null проверен выше; копируем строку сразу.
        let value = unsafe { CStr::from_ptr(ptr) }.to_string_lossy();
        value.into_owned()
    }

    pub(super) fn versions() -> LinkedImageLibs {
        // SAFETY: парные вызовы API libultrahdr — создать энкодер и сразу освободить;
        // null проверяется, указатель после освобождения не используется.
        let ultrahdr_encoder_ok = unsafe {
            let encoder = uhdr_create_encoder();
            if encoder.is_null() {
                false
            } else {
                uhdr_release_encoder(encoder);
                true
            }
        };
        // SAFETY: каждый указатель проверяется на null внутри version_string до
        // CStr::from_ptr; функции возвращают статические строки версий.
        LinkedImageLibs {
            libheif: version_string(unsafe { heif_get_version() }),
            libde265: version_string(unsafe { de265_get_version() }),
            libavif: version_string(unsafe { avifVersion() }),
            libraw: version_string(unsafe { libraw_version() }),
            libaom: version_string(unsafe { aom_codec_version_str() }),
            ultrahdr_encoder_ok,
        }
    }

    fn path_cstring(path: &Path) -> Result<CString, NativeImageError> {
        let bytes = path.to_string_lossy();
        CString::new(bytes.as_bytes())
            .map_err(|_| NativeImageError::InvalidInput("путь содержит NUL-байт".to_owned()))
    }

    fn heif_err(context: &str, err: HeifError) -> NativeImageError {
        let msg_raw = c_string(err.message);
        let msg = if msg_raw.is_empty() {
            format!("heif code={} subcode={}", err.code, err.subcode)
        } else {
            format!(
                "{context}: {msg_raw} (code={}, subcode={})",
                err.code, err.subcode
            )
        };
        match err.code {
            1 => NativeImageError::Io(msg),              // Input_does_not_exist
            2 => NativeImageError::InvalidInput(msg),    // Invalid_input
            3 | 4 => NativeImageError::Unsupported(msg), // Unsupported_filetype/feature
            _ => NativeImageError::Decode(msg),
        }
    }

    fn read_file_limited(path: &Path, limit: u64, what: &str) -> Result<Vec<u8>, NativeImageError> {
        let meta = std::fs::metadata(path)
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        if meta.len() > limit {
            return Err(NativeImageError::TooLarge(format!(
                "{what} больше {limit} байт — отклонено"
            )));
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        File::open(path)
            .and_then(|mut file| file.read_to_end(&mut bytes))
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        Ok(bytes)
    }

    fn uhdr_status(context: &str, info: UhdrErrorInfo) -> Result<(), NativeImageError> {
        if info.error_code == 0 {
            return Ok(());
        }
        let mut raw = Vec::new();
        for ch in info.detail {
            if ch == 0 {
                break;
            }
            raw.push(ch as u8);
        }
        let detail = String::from_utf8_lossy(&raw).trim().to_owned();
        let msg = if detail.is_empty() {
            format!("libultrahdr {context}: код {}", info.error_code)
        } else {
            format!("libultrahdr {context}: {detail} (код {})", info.error_code)
        };
        match info.error_code {
            3 => Err(NativeImageError::InvalidInput(msg)),
            6 => Err(NativeImageError::Unsupported(msg)),
            _ => Err(NativeImageError::Decode(msg)),
        }
    }

    struct UhdrDecoderGuard(*mut c_void);
    impl UhdrDecoderGuard {
        fn new() -> Result<Self, NativeImageError> {
            // SAFETY: uhdr_create_decoder возвращает новый декодер или null;
            // владение переходит обёртке, освобождается в Drop.
            let ptr = unsafe { uhdr_create_decoder() };
            if ptr.is_null() {
                Err(NativeImageError::Decode(
                    "libultrahdr: не удалось создать декодер".to_owned(),
                ))
            } else {
                Ok(Self(ptr))
            }
        }
    }
    impl Drop for UhdrDecoderGuard {
        fn drop(&mut self) {
            // SAFETY: указатель получен из uhdr_create_decoder и освобождается один раз.
            unsafe { uhdr_release_decoder(self.0) };
        }
    }

    struct UhdrEncoderGuard(*mut c_void);
    impl UhdrEncoderGuard {
        fn new() -> Result<Self, NativeImageError> {
            // SAFETY: uhdr_create_encoder возвращает новый энкодер или null;
            // владение переходит обёртке, освобождается в Drop.
            let ptr = unsafe { uhdr_create_encoder() };
            if ptr.is_null() {
                Err(NativeImageError::Decode(
                    "libultrahdr: не удалось создать энкодер".to_owned(),
                ))
            } else {
                Ok(Self(ptr))
            }
        }
    }
    impl Drop for UhdrEncoderGuard {
        fn drop(&mut self) {
            // SAFETY: указатель получен из uhdr_create_encoder и освобождается один раз.
            unsafe { uhdr_release_encoder(self.0) };
        }
    }

    fn copy_uhdr_mem_block(
        block: *const UhdrMemBlock,
        label: &str,
    ) -> Result<Vec<u8>, NativeImageError> {
        if block.is_null() {
            return Err(NativeImageError::Decode(format!(
                "libultrahdr не вернул {label}"
            )));
        }
        // SAFETY: указатель на структуру uhdr_mem_block_t получен от libultrahdr и
        // валиден на время жизни декодера; поля читаются до освобождения.
        let info = unsafe { &*block };
        if info.data.is_null() || info.data_sz == 0 {
            return Err(NativeImageError::Decode(format!(
                "libultrahdr вернул пустой {label}"
            )));
        }
        // SAFETY: data/data_sz описывают валидный буфер, принадлежащий декодеру;
        // копируем его в Vec, пока декодер жив.
        let bytes = unsafe { std::slice::from_raw_parts(info.data.cast::<u8>(), info.data_sz) };
        Ok(bytes.to_vec())
    }

    pub(super) fn uhdr_extract_impl(path: &Path) -> Result<UltraHdrComponents, NativeImageError> {
        let bytes = read_file_limited(path, 512 * 1024 * 1024, "Ultra HDR JPEG")?;
        if bytes.is_empty() {
            return Err(NativeImageError::InvalidInput(
                "пустой файл не может быть Ultra HDR JPEG".to_owned(),
            ));
        }
        let dec = UhdrDecoderGuard::new()?;
        let mut img = UhdrCompressedImage {
            // SAFETY-инвариант: буфер bytes жив до конца функции; libultrahdr читает его
            // во время probe и копирует сжатые компоненты во внутренние буферы.
            data: bytes.as_ptr().cast::<u8>().cast_mut().cast::<c_void>(),
            data_sz: bytes.len(),
            capacity: bytes.len(),
            cg: -1,
            ct: -1,
            range: -1,
        };
        // SAFETY: dec валиден; img указывает на локальную структуру с живым буфером.
        uhdr_status("dec_set_image", unsafe {
            uhdr_dec_set_image(dec.0, &mut img)
        })?;
        // SAFETY: dec валиден и получил изображение; probe разбирает заголовки.
        uhdr_status("dec_probe", unsafe { uhdr_dec_probe(dec.0) })?;
        // SAFETY: dec валиден после успешного probe; геттеры возвращают размеры.
        let width = unsafe { uhdr_dec_get_image_width(dec.0) };
        let height = unsafe { uhdr_dec_get_image_height(dec.0) };
        let gainmap_width = unsafe { uhdr_dec_get_gainmap_width(dec.0) };
        let gainmap_height = unsafe { uhdr_dec_get_gainmap_height(dec.0) };
        if width <= 0 || height <= 0 || gainmap_width <= 0 || gainmap_height <= 0 {
            return Err(NativeImageError::InvalidInput(
                "libultrahdr не определил размеры базового слоя/gain map".to_owned(),
            ));
        }
        // SAFETY: dec валиден; указатели на блоки принадлежат декодеру.
        let base_jpeg =
            copy_uhdr_mem_block(unsafe { uhdr_dec_get_base_image(dec.0) }, "base JPEG")?;
        // SAFETY: dec валиден; указатель на gain map принадлежит декодеру.
        let gainmap_jpeg = copy_uhdr_mem_block(
            unsafe { uhdr_dec_get_gainmap_image(dec.0) },
            "gain map JPEG",
        )?;
        // SAFETY: dec валиден; указатель на метаданные принадлежит декодеру.
        let meta_ptr = unsafe { uhdr_dec_get_gainmap_metadata(dec.0) };
        if meta_ptr.is_null() {
            return Err(NativeImageError::Decode(
                "libultrahdr не вернул метаданные gain map".to_owned(),
            ));
        }
        // SAFETY: meta_ptr валиден на время жизни декодера; копируем значение.
        let meta = unsafe { &*meta_ptr };
        Ok(UltraHdrComponents {
            base_jpeg,
            gainmap_jpeg,
            metadata: GainMapMetadata {
                max_content_boost: meta.max_content_boost,
                min_content_boost: meta.min_content_boost,
                gamma: meta.gamma,
                offset_sdr: meta.offset_sdr,
                offset_hdr: meta.offset_hdr,
                hdr_capacity_min: meta.hdr_capacity_min,
                hdr_capacity_max: meta.hdr_capacity_max,
                use_base_cg: meta.use_base_cg != 0,
            },
            width: width as u32,
            height: height as u32,
            gainmap_width: gainmap_width as u32,
            gainmap_height: gainmap_height as u32,
        })
    }

    pub(super) fn uhdr_encode_jpeg_impl(
        base_path: &Path,
        gainmap_path: &Path,
        metadata: &GainMapMetadata,
        output: &Path,
    ) -> Result<u64, NativeImageError> {
        let base = read_file_limited(base_path, 512 * 1024 * 1024, "base JPEG")?;
        let gainmap = read_file_limited(gainmap_path, 512 * 1024 * 1024, "gain map JPEG")?;
        if base.is_empty() || gainmap.is_empty() {
            return Err(NativeImageError::InvalidInput(
                "base/gain map JPEG пустые".to_owned(),
            ));
        }
        let mut base_img = UhdrCompressedImage {
            data: base.as_ptr().cast::<u8>().cast_mut().cast::<c_void>(),
            data_sz: base.len(),
            capacity: base.len(),
            // libultrahdr требует явный color gamut базового JPEG (0 = BT.709/sRGB).
            cg: 0,
            ct: -1,
            range: -1,
        };
        let mut gm_img = UhdrCompressedImage {
            data: gainmap.as_ptr().cast::<u8>().cast_mut().cast::<c_void>(),
            data_sz: gainmap.len(),
            capacity: gainmap.len(),
            cg: -1,
            ct: -1,
            range: -1,
        };
        let mut meta_c = UhdrGainMapMetadata {
            max_content_boost: metadata.max_content_boost,
            min_content_boost: metadata.min_content_boost,
            gamma: metadata.gamma,
            offset_sdr: metadata.offset_sdr,
            offset_hdr: metadata.offset_hdr,
            hdr_capacity_min: metadata.hdr_capacity_min,
            hdr_capacity_max: metadata.hdr_capacity_max,
            use_base_cg: c_int::from(metadata.use_base_cg),
        };
        let enc = UhdrEncoderGuard::new()?;
        // SAFETY: enc валиден; base_img указывает на живой буфер base; intent 2 =
        // UHDR_BASE_IMG (libultrahdr API).
        uhdr_status("enc_set_compressed_image", unsafe {
            uhdr_enc_set_compressed_image(enc.0, &mut base_img, 2)
        })?;
        // SAFETY: enc валиден; gm_img и meta_c — локальные структуры, живы до encode.
        uhdr_status("enc_set_gainmap_image", unsafe {
            uhdr_enc_set_gainmap_image(enc.0, &mut gm_img, &mut meta_c)
        })?;
        // SAFETY: enc валиден и получил base/gainmap/metadata; encode собирает поток.
        uhdr_status("encode", unsafe { uhdr_encode(enc.0) })?;
        // SAFETY: enc валиден после encode; поток принадлежит энкодеру до release.
        let stream = unsafe { uhdr_get_encoded_stream(enc.0) };
        if stream.is_null() {
            return Err(NativeImageError::Decode(
                "libultrahdr не вернул закодированный поток".to_owned(),
            ));
        }
        // SAFETY: stream — валидная структура uhdr_compressed_image_t, принадлежащая
        // энкодеру; копируем поток до освобождения enc.
        let info = unsafe { &*stream };
        if info.data.is_null() || info.data_sz == 0 {
            return Err(NativeImageError::Decode(
                "libultrahdr вернул пустой закодированный поток".to_owned(),
            ));
        }
        // SAFETY: data/data_sz описывают выходной буфер энкодера; копируем в Vec.
        let out_bytes =
            unsafe { std::slice::from_raw_parts(info.data.cast::<u8>(), info.data_sz) }.to_vec();
        if let Some(parent) = output.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| NativeImageError::Io(format!("{}: {e}", parent.display())))?;
            }
        }
        std::fs::write(output, &out_bytes)
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", output.display())))?;
        Ok(out_bytes.len() as u64)
    }

    struct HeifContext(*mut c_void);
    impl HeifContext {
        fn new() -> Result<Self, NativeImageError> {
            // SAFETY: heif_context_alloc возвращает новый контекст или null; владение
            // переходит обёртке, которая освобождает его в Drop.
            let ptr = unsafe { heif_context_alloc() };
            if ptr.is_null() {
                Err(NativeImageError::Decode(
                    "libheif: не удалось выделить контекст".to_owned(),
                ))
            } else {
                Ok(Self(ptr))
            }
        }
    }
    impl Drop for HeifContext {
        fn drop(&mut self) {
            // SAFETY: указатель получен из heif_context_alloc и ещё не освобождён;
            // heif_context_free вызывается ровно один раз.
            unsafe { heif_context_free(self.0) };
        }
    }

    struct HeifHandle(*mut c_void);
    impl Drop for HeifHandle {
        fn drop(&mut self) {
            // SAFETY: handle получен из heif_context_get_primary_image_handle и
            // принадлежит контексту; освобождается после использования.
            unsafe { heif_image_handle_release(self.0) };
        }
    }

    struct HeifImage(*mut c_void);
    impl Drop for HeifImage {
        fn drop(&mut self) {
            // SAFETY: image получен из heif_decode_image; освобождается один раз.
            unsafe { heif_image_release(self.0) };
        }
    }

    fn heif_open_primary(
        path: &Path,
    ) -> Result<(HeifContext, HeifHandle, u32, u32), NativeImageError> {
        let cpath = path_cstring(path)?;
        let ctx = HeifContext::new()?;
        // SAFETY: ctx валиден; cpath — NUL-терминированная строка; options=null разрешён.
        let err =
            unsafe { heif_context_read_from_file(ctx.0, cpath.as_ptr(), std::ptr::null_mut()) };
        if err.code != 0 {
            return Err(heif_err("libheif read", err));
        }
        // SAFETY: ctx валиден; возвращает число изображений верхнего уровня.
        let count = unsafe { heif_context_get_number_of_top_level_images(ctx.0) };
        if count < 1 {
            return Err(NativeImageError::InvalidInput(
                "файл не содержит изображений HEIF/AVIF".to_owned(),
            ));
        }
        let mut raw_handle: *mut c_void = std::ptr::null_mut();
        // SAFETY: ctx валиден; out_handle указывает на локальную переменную;
        // при успехе владение handle переходит обёртке.
        let err = unsafe { heif_context_get_primary_image_handle(ctx.0, &mut raw_handle) };
        if err.code != 0 || raw_handle.is_null() {
            return Err(heif_err("libheif primary image", err));
        }
        let handle = HeifHandle(raw_handle);
        // SAFETY: handle валиден до освобождения в Drop.
        let w = unsafe { heif_image_handle_get_width(handle.0) };
        // SAFETY: handle валиден до освобождения в Drop.
        let h = unsafe { heif_image_handle_get_height(handle.0) };
        if w <= 0 || h <= 0 {
            return Err(NativeImageError::InvalidInput(
                "libheif вернул некорректные размеры изображения".to_owned(),
            ));
        }
        let (wu, hu) = (w as u32, h as u32);
        Ok((ctx, handle, wu, hu))
    }

    pub(super) fn heif_probe(path: &Path) -> Result<(u32, u32), NativeImageError> {
        let (_ctx, _handle, w, h) = heif_open_primary(path)?;
        Ok((w, h))
    }

    pub(super) fn heif_details(path: &Path) -> Result<HeifProbeDetails, NativeImageError> {
        const MAX_METADATA_BLOCKS: usize = 64;
        const MAX_METADATA_BYTES: usize = 16 * 1024 * 1024;
        let (ctx, handle, w, h) = heif_open_primary(path)?;
        // SAFETY: ctx/handle валидны до конца функции (обёртки Drop освобождают позже).
        let alpha = unsafe { heif_image_handle_has_alpha_channel(handle.0) != 0 };
        // SAFETY: handle валиден; возвращает битность luma или -1.
        let bits_raw = unsafe { heif_image_handle_get_luma_bits_per_pixel(handle.0) };
        let luma_bits_per_pixel = u8::try_from(bits_raw)
            .ok()
            .filter(|bits| *bits > 0 && *bits <= 16);
        // SAFETY: handle валиден; размер ICC-профиля (0, если профиля нет).
        let has_raw_color_profile =
            unsafe { heif_image_handle_get_raw_color_profile_size(handle.0) } > 0;
        // SAFETY: ctx валиден; число изображений верхнего уровня >= 0.
        let top_level_images =
            u32::try_from(unsafe { heif_context_get_number_of_top_level_images(ctx.0) })
                .unwrap_or(0);
        // SAFETY: handle валиден; aux_filter=0 означает все вспомогательные изображения.
        let auxiliary_images =
            u32::try_from(unsafe { heif_image_handle_get_number_of_auxiliary_images(handle.0, 0) })
                .unwrap_or(0);
        // SAFETY: handle валиден; type_filter=null — все метаданные.
        let total_blocks_raw =
            unsafe { heif_image_handle_get_number_of_metadata_blocks(handle.0, std::ptr::null()) };
        let total_blocks = usize::try_from(total_blocks_raw).unwrap_or(0);
        let request_count = total_blocks.min(MAX_METADATA_BLOCKS);
        let mut ids = vec![0u32; request_count];
        let received = if request_count == 0 {
            0usize
        } else {
            let count_i32 = c_int::try_from(request_count).unwrap_or(0);
            // SAFETY: ids — буфер на request_count элементов; handle валиден;
            // type_filter=null; функция пишет не более count элементов.
            let got = unsafe {
                heif_image_handle_get_list_of_metadata_block_IDs(
                    handle.0,
                    std::ptr::null(),
                    ids.as_mut_ptr(),
                    count_i32,
                )
            };
            usize::try_from(got.clamp(0, count_i32)).unwrap_or(0)
        };
        let mut details = HeifProbeDetails {
            width: w,
            height: h,
            alpha,
            luma_bits_per_pixel,
            has_raw_color_profile,
            exif_blocks: Vec::new(),
            xmp_blocks: Vec::new(),
            metadata_blocks: u32::try_from(total_blocks).unwrap_or(u32::MAX),
            auxiliary_images,
            top_level_images,
        };
        for id in ids.into_iter().take(received) {
            // SAFETY: handle валиден; id получен из списка метаданных этого handle;
            // возвращаемые строки живут до следующего вызова libheif, копируются сразу.
            let type_name = unsafe { c_string(heif_image_handle_get_metadata_type(handle.0, id)) };
            // SAFETY: те же гарантии, что для type_name.
            let content_type =
                unsafe { c_string(heif_image_handle_get_metadata_content_type(handle.0, id)) };
            // SAFETY: handle и id валидны; размер метаданных (0 при отсутствии).
            let size = unsafe { heif_image_handle_get_metadata_size(handle.0, id) };
            if size == 0 {
                continue;
            }
            if size > MAX_METADATA_BYTES {
                return Err(NativeImageError::TooLarge(format!(
                    "метаданные {type_name:?} больше {} МиБ — probe отклонён",
                    MAX_METADATA_BYTES / (1024 * 1024)
                )));
            }
            let mut buf = vec![0u8; size];
            // SAFETY: buf имеет длину size, равную размеру метаданных; handle и id валидны;
            // out_data указывает на буфер, достаточный для записи size байт.
            let err = unsafe {
                heif_image_handle_get_metadata(handle.0, id, buf.as_mut_ptr().cast::<c_void>())
            };
            if err.code != 0 {
                return Err(heif_err("libheif metadata", err));
            }
            let type_lower = type_name.to_ascii_lowercase();
            let content_lower = content_type.to_ascii_lowercase();
            if type_lower == "exif" {
                details.exif_blocks.push(buf);
            } else if content_lower.contains("rdf+xml") || content_lower.contains("xmp") {
                details.xmp_blocks.push(buf);
            } else if type_lower == "mime" {
                let has_xmp_marker = buf
                    .windows(11)
                    .any(|window| window.eq_ignore_ascii_case(b"<x:xmpmeta"))
                    || buf
                        .windows(8)
                        .any(|window| window.eq_ignore_ascii_case(b"xap/1.0"));
                if has_xmp_marker {
                    details.xmp_blocks.push(buf);
                }
            }
        }
        Ok(details)
    }

    pub(super) fn jpeg_probe(path: &Path) -> Result<ImageProbeInfo, NativeImageError> {
        let meta = std::fs::metadata(path)
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        if meta.len() > 512 * 1024 * 1024 {
            return Err(NativeImageError::TooLarge(
                "JPEG больше 512 МиБ — probe отклонён".to_owned(),
            ));
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        File::open(path)
            .and_then(|mut file| file.read_to_end(&mut bytes))
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        let len = i32::try_from(bytes.len()).map_err(|_| {
            NativeImageError::TooLarge("JPEG больше i32::MAX байт — probe отклонён".to_owned())
        })?;
        // SAFETY: is_uhdr_image читает буфер данных длиной len (libultrahdr API);
        // буфер жив и достаточен на время вызова, len >= 0.
        let ultra_hdr = unsafe { is_uhdr_image(bytes.as_mut_ptr().cast::<c_void>(), len) != 0 };
        Ok(ImageProbeInfo {
            format: ImageFileFormat::Jpeg,
            width: None,
            height: None,
            ultra_hdr,
            decodable: true,
        })
    }

    struct LibRawGuard(*mut c_void);
    impl LibRawGuard {
        fn new() -> Result<Self, NativeImageError> {
            // SAFETY: libraw_init(0) выделяет дескриптор LibRaw или возвращает null;
            // владение переходит обёртке, освобождается в Drop через libraw_close.
            let ptr = unsafe { libraw_init(0) };
            if ptr.is_null() {
                Err(NativeImageError::Decode(
                    "LibRaw: не удалось инициализировать дескриптор".to_owned(),
                ))
            } else {
                Ok(Self(ptr))
            }
        }
    }
    impl Drop for LibRawGuard {
        fn drop(&mut self) {
            // SAFETY: дескриптор получен из libraw_init и освобождается один раз.
            unsafe { libraw_close(self.0) };
        }
    }

    struct RawImageGuard(*mut RawProcessedHeader);
    impl Drop for RawImageGuard {
        fn drop(&mut self) {
            // SAFETY: указатель получен из libraw_dcraw_make_mem_image и освобождается один раз.
            unsafe { libraw_dcraw_clear_mem(self.0) };
        }
    }

    fn raw_error(context: &str, code: c_int) -> NativeImageError {
        // SAFETY: libraw_strerror принимает код ошибки LibRaw и возвращает
        // статическую строку (или null); c_string безопасно обрабатывает null.
        let msg = c_string(unsafe { libraw_strerror(code) });
        if msg.is_empty() {
            NativeImageError::Decode(format!("LibRaw {context}: код {code}"))
        } else {
            NativeImageError::Decode(format!("LibRaw {context}: {msg} (код {code})"))
        }
    }

    pub(super) fn raw_probe(path: &Path) -> Result<(u32, u32), NativeImageError> {
        let cpath = path_cstring(path)?;
        let lr = LibRawGuard::new()?;
        // SAFETY: lr валиден; cpath — NUL-терминированная строка.
        let code = unsafe { libraw_open_file(lr.0, cpath.as_ptr()) };
        if code != 0 {
            return Err(raw_error("open", code));
        }
        // SAFETY: lr валиден и открыт; функции возвращают размеры изображения.
        let w = unsafe { libraw_get_iwidth(lr.0) };
        // SAFETY: lr валиден и открыт.
        let h = unsafe { libraw_get_iheight(lr.0) };
        if w <= 0 || h <= 0 {
            return Err(NativeImageError::InvalidInput(
                "LibRaw не определил размеры RAW-изображения".to_owned(),
            ));
        }
        Ok((w as u32, h as u32))
    }

    fn write_pam(
        path: &Path,
        width: u32,
        height: u32,
        channels: u8,
        rows: impl Iterator<Item = Vec<u8>>,
    ) -> Result<u64, NativeImageError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| NativeImageError::Io(format!("{}: {e}", parent.display())))?;
            }
        }
        let file = File::create(path)
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        let mut writer = BufWriter::new(file);
        let header = match channels {
            4 => format!(
                "P7\nWIDTH {width}\nHEIGHT {height}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n"
            ),
            _ => format!(
                "P7\nWIDTH {width}\nHEIGHT {height}\nDEPTH 3\nMAXVAL 255\nTUPLTYPE RGB\nENDHDR\n"
            ),
        };
        writer
            .write_all(header.as_bytes())
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        let expected_row = width as usize * usize::from(channels);
        for row in rows {
            if row.len() != expected_row {
                return Err(NativeImageError::Decode(format!(
                    "неожиданная длина строки PAM: {} != {expected_row}",
                    row.len()
                )));
            }
            writer
                .write_all(&row)
                .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        }
        writer
            .flush()
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?;
        drop(writer);
        let len = std::fs::metadata(path)
            .map_err(|e| NativeImageError::Io(format!("{}: {e}", path.display())))?
            .len();
        Ok(len)
    }

    pub(super) fn heif_decode_to_pam(
        path: &Path,
        output: &Path,
        max_pixels: u64,
        format: ImageFileFormat,
    ) -> Result<DecodedImageInfo, NativeImageError> {
        let (_ctx, handle, w, h) = heif_open_primary(path)?;
        let pixels = u64::from(w) * u64::from(h);
        if pixels > max_pixels {
            return Err(NativeImageError::TooLarge(format!(
                "изображение {w}x{h} ({pixels} пикс.) больше лимита {max_pixels}"
            )));
        }
        let mut raw_img: *mut c_void = std::ptr::null_mut();
        // SAFETY: handle валиден; out_img указывает на локальную переменную; RGB=1,
        // interleaved_RGBA=11, options=null — валидные значения API libheif.
        let err = unsafe { heif_decode_image(handle.0, &mut raw_img, 1, 11, std::ptr::null_mut()) };
        if err.code != 0 || raw_img.is_null() {
            return Err(heif_err("libheif decode", err));
        }
        let img = HeifImage(raw_img);
        // SAFETY: img валиден до освобождения в Drop; channel interleaved = 10.
        let iw = unsafe { heif_image_get_width(img.0, 10) };
        // SAFETY: img валиден до освобождения в Drop.
        let ih = unsafe { heif_image_get_height(img.0, 10) };
        if iw <= 0 || ih <= 0 {
            return Err(NativeImageError::Decode(
                "libheif вернул некорректные размеры после декодирования".to_owned(),
            ));
        }
        let (wu, hu) = (iw as u32, ih as u32);
        let mut stride: c_int = 0;
        // SAFETY: img валиден; возвращается указатель на плоскость и шаг строки;
        // указатель действителен, пока жив img (до конца функции).
        let plane = unsafe { heif_image_get_plane_readonly(img.0, 10, &mut stride) };
        if plane.is_null() || stride <= 0 {
            return Err(NativeImageError::Decode(
                "libheif не вернул плоскость interleaved RGBA".to_owned(),
            ));
        }
        let row_bytes = wu as usize * 4;
        if (stride as usize) < row_bytes {
            return Err(NativeImageError::Decode(format!(
                "libheif stride {} меньше строки {row_bytes}",
                stride
            )));
        }
        let stride_usize = stride as usize;
        let rows = (0..hu as usize).map(|row| {
            // SAFETY: plane указывает на буфер изображения высотой hu строк и шагом
            // stride_usize; смещение row*stride + row_bytes не выходит за буфер.
            let slice =
                unsafe { std::slice::from_raw_parts(plane.add(row * stride_usize), row_bytes) };
            slice.to_vec()
        });
        let bytes_written = write_pam(output, wu, hu, 4, rows)?;
        Ok(DecodedImageInfo {
            format,
            width: wu,
            height: hu,
            bytes_written,
            rgba: true,
        })
    }

    pub(super) fn raw_decode_to_pam(
        path: &Path,
        output: &Path,
        max_pixels: u64,
    ) -> Result<DecodedImageInfo, NativeImageError> {
        let cpath = path_cstring(path)?;
        let lr = LibRawGuard::new()?;
        // SAFETY: lr валиден; cpath — NUL-терминированная строка.
        let code = unsafe { libraw_open_file(lr.0, cpath.as_ptr()) };
        if code != 0 {
            return Err(raw_error("open", code));
        }
        // SAFETY: lr валиден и открыт.
        let w = unsafe { libraw_get_iwidth(lr.0) };
        // SAFETY: lr валиден и открыт.
        let h = unsafe { libraw_get_iheight(lr.0) };
        if w <= 0 || h <= 0 {
            return Err(NativeImageError::InvalidInput(
                "LibRaw не определил размеры RAW".to_owned(),
            ));
        }
        let (wu, hu) = (w as u32, h as u32);
        let pixels = u64::from(wu) * u64::from(hu);
        if pixels > max_pixels {
            return Err(NativeImageError::TooLarge(format!(
                "RAW {wu}x{hu} ({pixels} пикс.) больше лимита {max_pixels}"
            )));
        }
        // SAFETY: lr валиден и открыт.
        let code = unsafe { libraw_unpack(lr.0) };
        if code != 0 {
            return Err(raw_error("unpack", code));
        }
        // SAFETY: lr валиден, данные распакованы.
        let code = unsafe { libraw_dcraw_process(lr.0) };
        if code != 0 {
            return Err(raw_error("process", code));
        }
        let mut errc: c_int = 0;
        // SAFETY: lr валиден после обработки; errc указывает на локальную переменную;
        // при успехе возвращается выделенный буфер, освобождаемый RawImageGuard.
        let raw_ptr = unsafe { libraw_dcraw_make_mem_image(lr.0, &mut errc) };
        if errc != 0 || raw_ptr.is_null() {
            return Err(raw_error("make_mem_image", errc));
        }
        let img = RawImageGuard(raw_ptr);
        // SAFETY: img указывает на валидный заголовок libraw_processed_image_t;
        // читаем первые 16 байт (repr(C) структура соответствует C-раскладке).
        let header = unsafe { &*img.0.cast::<RawProcessedHeader>() };
        if header.bits != 8 || !(header.colors == 3 || header.colors == 4) {
            return Err(NativeImageError::Unsupported(format!(
                "LibRaw вернул неподдерживаемый формат: bits={}, colors={}",
                header.bits, header.colors
            )));
        }
        let (iw, ih) = (u32::from(header.width), u32::from(header.height));
        if iw != wu || ih != hu {
            return Err(NativeImageError::Decode(format!(
                "LibRaw вернул размеры {iw}x{ih}, ожидалось {wu}x{hu}"
            )));
        }
        let channels = header.colors as u8;
        let data_size = header.data_size as usize;
        let needed = iw as usize * ih as usize * usize::from(channels);
        if data_size < needed {
            return Err(NativeImageError::Decode(format!(
                "LibRaw вернул data_size={data_size} < {needed}"
            )));
        }
        // SAFETY: данные идут сразу за заголовком libraw_processed_image_t (смещение 16,
        // подтверждено тестом); буфер имеет data_size >= needed байт и жив, пока жив img.
        let data = unsafe { (img.0.cast::<u8>()).add(std::mem::size_of::<RawProcessedHeader>()) };
        let row_bytes = iw as usize * usize::from(channels);
        let rows = (0..ih as usize).map(|row| {
            // SAFETY: смещение row*row_bytes находится в пределах data_size.
            let slice = unsafe { std::slice::from_raw_parts(data.add(row * row_bytes), row_bytes) };
            slice.to_vec()
        });
        let bytes_written = write_pam(output, iw, ih, channels, rows)?;
        Ok(DecodedImageInfo {
            format: ImageFileFormat::Raw,
            width: iw,
            height: ih,
            bytes_written,
            rgba: channels == 4,
        })
    }

    /// Проверка раскладки заголовка LibRaw (16 байт до данных).
    #[cfg(test)]
    pub(super) fn raw_header_size() -> usize {
        std::mem::size_of::<RawProcessedHeader>()
    }
}

/// Версии слинкованных библиотек или `None`, если нативные библиотеки не подключены.
#[must_use]
pub fn linked_versions() -> Option<LinkedImageLibs> {
    #[cfg(has_image_libs)]
    {
        Some(imp::versions())
    }
    #[cfg(not(has_image_libs))]
    {
        None
    }
}

fn unlinked_error() -> NativeImageError {
    NativeImageError::Unsupported(
        "нативные image-libs не слинкованы (соберите native/scripts/build-image-libs.sh)"
            .to_owned(),
    )
}

/// Probe JPEG/HEIC/HEIF/AVIF/RAW: формат, размеры (где доступно), Ultra HDR, декодируемость.
pub fn probe_path(path: &Path) -> Result<ImageProbeInfo, NativeImageError> {
    if !linked() {
        return Err(unlinked_error());
    }
    match detect_format(path) {
        ImageFileFormat::Jpeg => {
            #[cfg(has_image_libs)]
            {
                imp::jpeg_probe(path)
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        ImageFileFormat::Avif | ImageFileFormat::Heif => {
            #[cfg(has_image_libs)]
            {
                let format = detect_format(path);
                let (width, height) = imp::heif_probe(path)?;
                Ok(ImageProbeInfo {
                    format,
                    width: Some(width),
                    height: Some(height),
                    ultra_hdr: false,
                    decodable: true,
                })
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        ImageFileFormat::Raw => {
            #[cfg(has_image_libs)]
            {
                let (width, height) = imp::raw_probe(path)?;
                Ok(ImageProbeInfo {
                    format: ImageFileFormat::Raw,
                    width: Some(width),
                    height: Some(height),
                    ultra_hdr: false,
                    decodable: true,
                })
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        ImageFileFormat::Unknown => Err(NativeImageError::Unsupported(format!(
            "формат файла «{}» не обрабатывается нативными обёртками (JPEG/PNG/WebP и др. — FFmpeg-путь)",
            path.display()
        ))),
    }
}

/// Подробный probe HEIF/AVIF через libheif (шаг 29): размеры, альфа, битность,
/// ICC, EXIF/XMP-блоки, число aux/top-level изображений.
pub fn probe_heif_details(path: &Path) -> Result<HeifProbeDetails, NativeImageError> {
    if !linked() {
        return Err(unlinked_error());
    }
    #[cfg(has_image_libs)]
    {
        imp::heif_details(path)
    }
}

/// Probe RAW-файла через LibRaw без проверки расширения (для fd/путей без суффикса).
pub fn probe_raw_file(path: &Path) -> Result<(u32, u32), NativeImageError> {
    if !linked() {
        return Err(unlinked_error());
    }
    #[cfg(has_image_libs)]
    {
        imp::raw_probe(path)
    }
}

/// Декодирует AVIF/HEIC/HEIF/RAW в промежуточный PAM (RGB/RGBA 8-бит) для FFmpeg-конвейера.
///
/// JPEG/PNG/WebP и неизвестные форматы здесь не декодируются (их читает FFmpeg);
/// для Ultra HDR JPEG полный decode/gain map подключается шагом 13.
pub fn decode_to_pam_file(
    input: &Path,
    output: &Path,
    max_pixels: u64,
) -> Result<DecodedImageInfo, NativeImageError> {
    if max_pixels == 0 {
        return Err(NativeImageError::TooLarge(
            "max_pixels должен быть больше 0".to_owned(),
        ));
    }
    if !linked() {
        return Err(unlinked_error());
    }
    match detect_format(input) {
        ImageFileFormat::Avif | ImageFileFormat::Heif => {
            #[cfg(has_image_libs)]
            {
                imp::heif_decode_to_pam(input, output, max_pixels, detect_format(input))
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        ImageFileFormat::Raw => {
            #[cfg(has_image_libs)]
            {
                imp::raw_decode_to_pam(input, output, max_pixels)
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        ImageFileFormat::Jpeg => Err(NativeImageError::Unsupported(
            "JPEG декодируется FFmpeg-путём; libultrahdr используется для probe/gain map (шаг 13)"
                .to_owned(),
        )),
        ImageFileFormat::Unknown => Err(NativeImageError::Unsupported(format!(
            "нативное декодирование для «{}» не поддерживается",
            input.display()
        ))),
    }
}

/// Извлекает сжатые base/gainmap JPEG и метаданные из Ultra HDR JPEG (libultrahdr).
///
/// Используется `shrink-image` для сохранения Ultra HDR/ProXDR gain map при
/// перекодировании JPEG→JPEG: base и gain map перекодируются FFmpeg, затем
/// собираются обратно в Ultra HDR JPEG через [`ultrahdr_encode_jpeg`].
pub fn ultrahdr_extract(input: &Path) -> Result<UltraHdrComponents, NativeImageError> {
    if !linked() {
        return Err(unlinked_error());
    }
    match detect_format(input) {
        ImageFileFormat::Jpeg => {
            #[cfg(has_image_libs)]
            {
                imp::uhdr_extract_impl(input)
            }
            #[cfg(not(has_image_libs))]
            {
                Err(unlinked_error())
            }
        }
        other => Err(NativeImageError::Unsupported(format!(
            "извлечение gain map поддерживается только для JPEG, получено {other:?} ({})",
            input.display()
        ))),
    }
}

/// Собирает Ultra HDR JPEG из сжатых base/gainmap JPEG и метаданных (libultrahdr).
///
/// Возвращает размер записанного файла; ошибки типизированы.
pub fn ultrahdr_encode_jpeg(
    base_jpeg: &Path,
    gainmap_jpeg: &Path,
    metadata: &GainMapMetadata,
    output: &Path,
) -> Result<u64, NativeImageError> {
    if !linked() {
        return Err(unlinked_error());
    }
    #[cfg(has_image_libs)]
    {
        imp::uhdr_encode_jpeg_impl(base_jpeg, gainmap_jpeg, metadata, output)
    }
    #[cfg(not(has_image_libs))]
    {
        let _ = (base_jpeg, gainmap_jpeg, metadata, output);
        Err(unlinked_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_detection_and_needs_decode() {
        assert_eq!(detect_format(Path::new("a.JPG")), ImageFileFormat::Jpeg);
        assert_eq!(detect_format(Path::new("a.avif")), ImageFileFormat::Avif);
        assert_eq!(detect_format(Path::new("a.HEIC")), ImageFileFormat::Heif);
        assert_eq!(detect_format(Path::new("a.dng")), ImageFileFormat::Raw);
        assert_eq!(
            detect_format(Path::new("a.unknown")),
            ImageFileFormat::Unknown
        );
        assert!(!needs_native_decode(Path::new("a.jpg")));
        assert!(!needs_native_decode(Path::new("a.avif")));
        assert!(needs_native_decode(Path::new("a.heic")));
        assert!(needs_native_decode(Path::new("a.CR2")));
    }

    #[test]
    fn linked_versions_are_available_and_plausible() {
        if !linked() {
            eprintln!("shrink-native: image-libs не собраны — тест пропущен");
            return;
        }
        let v = linked_versions().expect("linked() == true, но linked_versions() == None");
        assert!(v.libheif.starts_with("1.23"), "libheif: {}", v.libheif);
        assert!(v.libde265.starts_with("1.0"), "libde265: {}", v.libde265);
        assert!(v.libavif.starts_with("1.4"), "libavif: {}", v.libavif);
        assert!(v.libraw.contains("0.22"), "libraw: {}", v.libraw);
        assert!(v.libaom.contains("3.15"), "libaom: {}", v.libaom);
        assert!(
            v.ultrahdr_encoder_ok,
            "libultrahdr: не удалось создать энкодер"
        );
        #[cfg(has_image_libs)]
        assert_eq!(
            imp::raw_header_size(),
            16,
            "смещение данных libraw_processed_image_t"
        );
    }

    #[cfg(has_image_libs)]
    mod fixture_tests {
        use std::fs;
        use std::path::PathBuf;
        use std::process::Command;

        use tempfile::tempdir;

        use super::super::*;

        fn host_ffmpeg() -> PathBuf {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
            let bin = root.join("native/host/bin/ffmpeg");
            if bin.exists() {
                bin
            } else {
                PathBuf::from("ffmpeg")
            }
        }

        fn run_ffmpeg(args: &[&str]) {
            let status = Command::new(host_ffmpeg())
                .args(args)
                .status()
                .expect("не удалось запустить host ffmpeg для фикстуры");
            assert!(
                status.success(),
                "host ffmpeg завершился с ошибкой для фикстуры"
            );
        }

        #[test]
        #[ignore = "требует host image-libs и host ffmpeg (шаг 12.2: native_decode)"]
        fn native_decode_avif_jpeg_and_error_paths() {
            if !linked() {
                eprintln!("shrink-native: image-libs не собраны — native_decode пропущен");
                return;
            }
            let dir = tempdir().unwrap();
            let avif = dir.path().join("fixture.avif");
            run_ffmpeg(&[
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=64x48:rate=1,noise=alls=8:allf=t+u",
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
            ]);

            let probe = probe_path(&avif).expect("probe AVIF должна пройти");
            assert_eq!(probe.format, ImageFileFormat::Avif);
            assert_eq!((probe.width, probe.height), (Some(64), Some(48)));
            assert!(!probe.ultra_hdr);
            assert!(probe.decodable);

            let pam = dir.path().join("out.pam");
            let decoded = decode_to_pam_file(&avif, &pam, 1_000_000).expect("AVIF decode");
            assert_eq!((decoded.width, decoded.height), (64, 48));
            assert!(decoded.rgba);
            assert_eq!(decoded.format, ImageFileFormat::Avif);
            let pam_bytes = fs::read(&pam).unwrap();
            assert_eq!(decoded.bytes_written, pam_bytes.len() as u64);
            let header = String::from_utf8_lossy(&pam_bytes[..pam_bytes.len().min(80)]).to_string();
            assert!(
                header.starts_with("P7\nWIDTH 64\nHEIGHT 48\nDEPTH 4\n"),
                "PAM header: {header:?}"
            );
            // Проверяем, что FFmpeg читает наш PAM (Alpha сохраняется).
            let converted = dir.path().join("from_pam.webp");
            run_ffmpeg(&[
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-i",
                pam.to_str().unwrap(),
                "-c:v",
                "libwebp",
                converted.to_str().unwrap(),
            ]);
            assert!(fs::metadata(&converted).unwrap().len() > 100);

            // Лимит пикселей срабатывает до декодирования/записи.
            let limited = dir.path().join("limited.pam");
            let err = decode_to_pam_file(&avif, &limited, 10).unwrap_err();
            assert!(matches!(err, NativeImageError::TooLarge(_)), "{err:?}");
            assert!(!limited.exists());

            // Обычный JPEG: probe через libultrahdr говорит ultra_hdr=false.
            let jpeg = dir.path().join("plain.jpg");
            run_ffmpeg(&[
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=32x24:rate=1",
                "-frames:v",
                "1",
                jpeg.to_str().unwrap(),
            ]);
            let jpeg_probe = probe_path(&jpeg).expect("probe JPEG");
            assert_eq!(jpeg_probe.format, ImageFileFormat::Jpeg);
            assert!(!jpeg_probe.ultra_hdr);
            assert!(decode_to_pam_file(&jpeg, &dir.path().join("j.pam"), 100_000).is_err());

            // Битые HEIC/RAW/неизвестные файлы возвращают типизированную ошибку, не паникуя.
            let bad_heic = dir.path().join("bad.heic");
            fs::write(&bad_heic, b"this is not a heif file").unwrap();
            assert!(probe_path(&bad_heic).is_err());
            assert!(
                decode_to_pam_file(&bad_heic, &dir.path().join("bad_heic.pam"), 100_000).is_err()
            );
            let bad_raw = dir.path().join("bad.dng");
            fs::write(&bad_raw, b"not a raw image").unwrap();
            assert!(
                decode_to_pam_file(&bad_raw, &dir.path().join("bad_raw.pam"), 100_000).is_err()
            );
            let unknown = dir.path().join("file.bin");
            fs::write(&unknown, b"xyz").unwrap();
            assert!(matches!(
                probe_path(&unknown),
                Err(NativeImageError::Unsupported(_))
            ));
            assert!(
                decode_to_pam_file(
                    &dir.path().join("missing.avif"),
                    &dir.path().join("m.pam"),
                    100
                )
                .is_err()
            );
        }

        #[test]
        #[ignore = "требует host image-libs и host ffmpeg (шаг 13: feature_preservation)"]
        fn feature_preservation_ultrahdr_components_roundtrip() {
            if !linked() {
                eprintln!("shrink-native: image-libs не собраны — feature_preservation пропущен");
                return;
            }
            let dir = tempdir().unwrap();
            let base = dir.path().join("base.jpg");
            let gainmap = dir.path().join("gainmap.jpg");
            for out in [&base, &gainmap] {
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
                    out.to_str().unwrap(),
                ]);
            }
            let metadata = GainMapMetadata {
                max_content_boost: [3.0, 3.0, 3.0],
                min_content_boost: [1.0625, 1.0625, 1.0625],
                gamma: [1.0, 1.0, 1.0],
                offset_sdr: [0.015625, 0.015625, 0.015625],
                offset_hdr: [0.015625, 0.015625, 0.015625],
                hdr_capacity_min: 1.0,
                hdr_capacity_max: 3.0,
                use_base_cg: true,
            };
            let uhdr = dir.path().join("ultra.jpg");
            let written = ultrahdr_encode_jpeg(&base, &gainmap, &metadata, &uhdr)
                .expect("libultrahdr encode");
            assert_eq!(written, fs::metadata(&uhdr).unwrap().len());
            let probe = probe_path(&uhdr).expect("probe Ultra HDR");
            assert!(
                probe.ultra_hdr,
                "is_uhdr_image должен подтвердить Ultra HDR"
            );
            assert!(probe.decodable);

            let components = ultrahdr_extract(&uhdr).expect("извлечение компонентов gain map");
            assert_eq!((components.width, components.height), (64, 48));
            assert_eq!(
                (components.gainmap_width, components.gainmap_height),
                (64, 48)
            );
            assert!(!components.base_jpeg.is_empty());
            assert!(!components.gainmap_jpeg.is_empty());
            assert!(components.metadata.use_base_cg);
            assert!((components.metadata.hdr_capacity_max - 3.0).abs() < 1e-3);

            // Повторная сборка из извлечённых компонентов остаётся валидным Ultra HDR JPEG.
            let rebuilt = dir.path().join("rebuilt.jpg");
            ultrahdr_encode_jpeg(
                &uhdr_to_temp(&dir, "base.j", &components.base_jpeg),
                &uhdr_to_temp(&dir, "gm.j", &components.gainmap_jpeg),
                &components.metadata,
                &rebuilt,
            )
            .expect("повторная сборка Ultra HDR");
            assert!(probe_path(&rebuilt).expect("probe rebuilt").ultra_hdr);

            // Обычный JPEG не является Ultra HDR: извлечение возвращает ошибку.
            assert!(ultrahdr_extract(&base).is_err());
        }

        fn uhdr_to_temp(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
            let path = dir.path().join(name);
            fs::write(&path, bytes).unwrap();
            path
        }

        #[test]
        #[ignore = "требует реальных фикстур из SHRINK_HEIC_FIXTURE / SHRINK_RAW_FIXTURE (native_decode_fixture_env)"]
        fn native_decode_fixture_env() {
            if !linked() {
                eprintln!("shrink-native: image-libs не собраны — fixture_env пропущен");
                return;
            }
            let mut checked = 0usize;
            if let Ok(heic) = std::env::var("SHRINK_HEIC_FIXTURE") {
                let path = PathBuf::from(heic);
                let probe = probe_path(&path).expect("probe HEIC-фикстуры");
                assert_eq!(probe.format, ImageFileFormat::Heif);
                assert!(probe.width.is_some() && probe.height.is_some());
                let out = std::env::temp_dir()
                    .join(format!("shrink-heic-fixture-{}.pam", std::process::id()));
                let decoded =
                    decode_to_pam_file(&path, &out, 50_000_000).expect("decode HEIC-фикстуры");
                assert!(decoded.width > 0 && decoded.height > 0);
                let _ = fs::remove_file(&out);
                checked += 1;
            }
            if let Ok(raw) = std::env::var("SHRINK_RAW_FIXTURE") {
                let path = PathBuf::from(raw);
                let probe = probe_path(&path).expect("probe RAW-фикстуры");
                assert_eq!(probe.format, ImageFileFormat::Raw);
                assert!(probe.width.is_some() && probe.height.is_some());
                let out = std::env::temp_dir()
                    .join(format!("shrink-raw-fixture-{}.pam", std::process::id()));
                let decoded =
                    decode_to_pam_file(&path, &out, 50_000_000).expect("decode RAW-фикстуры");
                assert!(decoded.width > 0 && decoded.height > 0);
                let _ = fs::remove_file(&out);
                checked += 1;
            }
            if checked == 0 {
                eprintln!(
                    "SKIPPED: реальные HEIC/RAW фикстуры не заданы (SHRINK_HEIC_FIXTURE/SHRINK_RAW_FIXTURE)"
                );
            }
        }
    }
}
