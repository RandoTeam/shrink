//! Байтовая детекция дополнений фото: ICC/EXIF/XMP/GPS, Motion Photo, Ultra HDR/ProXDR,
//! анимации, альфа-канал. Без lib-вызовов: работает на любом host/Android.
//!
//! Детектор намеренно консервативен: он лишь обнаруживает признаки дополнений в
//! контейнере (JPEG APP-сегменты, PNG-чанки, WebP-чанки, GIF-кадры). Подтверждение
//! сохранения после конвертации выполняет post-probe через этот же детектор +
//! `shrink_native::probe_path` для Ultra HDR JPEG.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use shrink_core::FeatureId;

use crate::ImageError;
use crate::animation;
use crate::gainmap::{XmpMarkers, contains_ascii_ci, scan_xmp_markers};

const MAX_SCAN_BYTES: u64 = 512 * 1024 * 1024;

/// Верхнеуровневые APP-сегменты JPEG до SOS (`(маркер, payload)`).
#[must_use]
pub(crate) fn jpeg_app_segments(data: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut out = Vec::new();
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return out;
    }
    let mut i = 2usize;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < data.len() && data[j] == 0xFF {
            j += 1;
        }
        if j >= data.len() {
            break;
        }
        let marker = data[j];
        let seg_start = j + 1;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            i = seg_start;
            continue;
        }
        if seg_start + 2 > data.len() {
            break;
        }
        let len = usize::from(u16::from_be_bytes([data[seg_start], data[seg_start + 1]]));
        if len < 2 || seg_start + len > data.len() {
            break;
        }
        let payload = &data[seg_start + 2..seg_start + len];
        if (0xE0..=0xEF).contains(&marker) || marker == 0xFE {
            out.push((marker, payload.to_vec()));
        }
        i = seg_start + len;
    }
    out
}

/// Конец основного JPEG-потока (позиция сразу после маркера EOI `FF D9`).
///
/// Учитывает маркеры-сегменты до SOS и байтовое stuffing/restart-маркеры в
/// энтропийных данных. Возвращает `None` для повреждённого/обрезанного JPEG.
#[must_use]
pub(crate) fn jpeg_main_end(data: &[u8]) -> Option<usize> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    let mut in_scan = false;
    while i + 1 < data.len() {
        if !in_scan {
            if data[i] != 0xFF {
                return None;
            }
            let mut j = i + 1;
            while j < data.len() && data[j] == 0xFF {
                j += 1;
            }
            if j >= data.len() {
                return None;
            }
            let marker = data[j];
            if marker == 0xD9 {
                return Some(j + 1);
            }
            if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                i = j + 1;
                continue;
            }
            if marker == 0xDA {
                if j + 1 + 2 > data.len() {
                    return None;
                }
                let len = usize::from(u16::from_be_bytes([data[j + 1], data[j + 2]]));
                if len < 2 || j + 1 + len > data.len() {
                    return None;
                }
                i = j + 1 + len;
                in_scan = true;
                continue;
            }
            if j + 1 + 2 > data.len() {
                return None;
            }
            let len = usize::from(u16::from_be_bytes([data[j + 1], data[j + 2]]));
            if len < 2 || j + 1 + len > data.len() {
                return None;
            }
            i = j + 1 + len;
        } else if data[i] == 0xFF {
            let mut j = i + 1;
            while j < data.len() && data[j] == 0xFF {
                j += 1;
            }
            if j >= data.len() {
                return None;
            }
            let marker = data[j];
            if marker == 0xD9 {
                return Some(j + 1);
            }
            if marker == 0x00 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                i = j + 1;
            } else {
                // Маркер вне скана (например, следующий скан после DHT/DQT).
                in_scan = false;
                i = i.max(j.saturating_sub(1));
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Хвост Motion Photo после EOI, если он похож на встроенный MP4 (начинается с `ftyp`)
/// или содержит его в первых 64 байтах. Возвращает срез видео-полезной нагрузки.
#[must_use]
pub(crate) fn motion_trailer(data: &[u8]) -> Option<&[u8]> {
    let end = jpeg_main_end(data)?;
    if end >= data.len() {
        return None;
    }
    let tail = &data[end..];
    let head_len = tail.len().min(64);
    let has_ftyp = tail[..head_len].windows(4).any(|w| w == b"ftyp");
    if tail.len() >= 8 && has_ftyp {
        Some(tail)
    } else {
        None
    }
}

/// Разметка IFD0 в EXIF/TIFF-payload (сырой TIFF или с префиксом `Exif\0\0`).
struct Ifd0 {
    little_endian: bool,
    count: usize,
    count_pos: usize,
    entries_start: usize,
    entries_end: usize,
}

fn read_u16(data: &[u8], little: bool, pos: usize) -> Option<u16> {
    let bytes = data.get(pos..pos + 2)?;
    let arr = [bytes[0], bytes[1]];
    Some(if little {
        u16::from_le_bytes(arr)
    } else {
        u16::from_be_bytes(arr)
    })
}

fn read_u32(data: &[u8], little: bool, pos: usize) -> Option<u32> {
    let bytes = data.get(pos..pos + 4)?;
    let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
    Some(if little {
        u32::from_le_bytes(arr)
    } else {
        u32::from_be_bytes(arr)
    })
}

fn ifd0(payload: &[u8]) -> Option<Ifd0> {
    let prefix = if payload.starts_with(b"Exif\0\0") {
        6
    } else {
        0
    };
    let tiff = payload.get(prefix..)?;
    let little_endian = if tiff.starts_with(b"II*\0") {
        true
    } else if tiff.starts_with(b"MM\0*") {
        false
    } else {
        return None;
    };
    let ifd_offset = read_u32(tiff, little_endian, 4)? as usize;
    let count_pos = prefix.checked_add(ifd_offset)?;
    let count = usize::from(read_u16(payload, little_endian, count_pos)?);
    let entries_start = count_pos + 2;
    let entries_end = entries_start
        .checked_add(count.checked_mul(12)?)?
        .checked_add(4)?;
    if entries_end > payload.len() {
        return None;
    }
    Some(Ifd0 {
        little_endian,
        count,
        count_pos,
        entries_start,
        entries_end,
    })
}

fn ifd0_has_gps_tag(payload: &[u8]) -> bool {
    let Some(layout) = ifd0(payload) else {
        return false;
    };
    for index in 0..layout.count {
        let pos = layout.entries_start + index * 12;
        if read_u16(payload, layout.little_endian, pos) == Some(0x8825) {
            return true;
        }
    }
    false
}

/// Есть ли в EXIF ссылка на GPS IFD (тег GPSInfo 0x8825 в IFD0).
#[must_use]
pub(crate) fn exif_has_gps(payload: &[u8]) -> bool {
    ifd0_has_gps_tag(payload)
}

/// Убирает тег GPSInfo (0x8825) из IFD0, сохраняя остальные EXIF-теги и смещения
/// данных (слот записи заменяется нулевым padding'ом, длина TIFF не меняется).
///
/// Возвращает `None`, если GPS-тега в IFD0 нет (payload не нужно менять).
#[must_use]
pub(crate) fn strip_exif_gps(payload: &[u8]) -> Option<Vec<u8>> {
    let layout = ifd0(payload)?;
    let mut kept = Vec::with_capacity(layout.count * 12);
    let mut removed = 0usize;
    for index in 0..layout.count {
        let pos = layout.entries_start + index * 12;
        let entry = &payload[pos..pos + 12];
        if read_u16(payload, layout.little_endian, pos) == Some(0x8825) {
            removed += 1;
        } else {
            kept.extend_from_slice(entry);
        }
    }
    if removed == 0 {
        return None;
    }
    let new_count = layout.count - removed;
    let count_u16 = u16::try_from(new_count).ok()?;
    let count_bytes = if layout.little_endian {
        count_u16.to_le_bytes()
    } else {
        count_u16.to_be_bytes()
    };
    let pixel_tail = &payload[layout.entries_end..];
    let mut out = Vec::with_capacity(payload.len());
    out.extend_from_slice(&payload[..layout.count_pos]);
    out.extend_from_slice(&count_bytes);
    out.extend_from_slice(&kept);
    // next-IFD pointer (4 байта) сохраняем как есть.
    out.extend_from_slice(&payload[layout.entries_end - 4..layout.entries_end]);
    out.extend(std::iter::repeat_n(0u8, removed * 12));
    out.extend_from_slice(pixel_tail);
    debug_assert_eq!(out.len(), payload.len());
    Some(out)
}

fn scan_jpeg(data: &[u8]) -> BTreeSet<FeatureId> {
    let mut features = BTreeSet::new();
    let mut motion = false;
    let mut has_mpf = false;
    let segments = jpeg_app_segments(data);
    for (marker, payload) in &segments {
        match marker {
            0xE1 => {
                if payload.starts_with(b"Exif\0\0") {
                    features.insert(FeatureId::ExifXmp);
                    if exif_has_gps(payload) {
                        features.insert(FeatureId::GpsLocation);
                    }
                } else if contains_ascii_ci(payload, b"xap/1.0")
                    || contains_ascii_ci(payload, b"x:xmpmeta")
                {
                    features.insert(FeatureId::ExifXmp);
                    let markers: XmpMarkers = scan_xmp_markers(payload);
                    motion |= markers.motion;
                    if markers.ultra_hdr {
                        features.insert(FeatureId::UltraHdrGainmap);
                    }
                    if markers.proxdr {
                        features.insert(FeatureId::HdrGainmapProxdr);
                    }
                }
            }
            0xE2 => {
                if payload.starts_with(b"ICC_PROFILE\0") {
                    features.insert(FeatureId::IccProfile);
                } else if contains_ascii_ci(payload, b"urn:iso:std:iso:ts:21496") {
                    // ISO 21496-1 gain map metadata (Ultra HDR JPEG, libultrahdr).
                    features.insert(FeatureId::UltraHdrGainmap);
                } else if payload.starts_with(b"MPF\0") {
                    has_mpf = true;
                }
            }
            0xED => {
                // APP13 (Photoshop IRB/IPTC) относится к метаданным EXIF/XMP/IPTC.
                features.insert(FeatureId::ExifXmp);
            }
            _ => {}
        }
    }
    // Встроенное видео Motion Photo после EOI (обычно с MPF-индексом).
    if motion || (has_mpf && motion_trailer(data).is_some()) {
        features.insert(FeatureId::MotionPhoto);
    }
    features
}

fn scan_png(data: &[u8]) -> BTreeSet<FeatureId> {
    let mut features = BTreeSet::new();
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return features;
    }
    let mut has_trns = false;
    let mut i = 8usize;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        let start = i + 8;
        let end = start.saturating_add(len).min(data.len());
        let payload = &data[start..end];
        match kind {
            b"IHDR" => {
                if payload.len() >= 10 {
                    let color_type = payload[9];
                    if color_type == 4 || color_type == 6 {
                        features.insert(FeatureId::AlphaChannel);
                    }
                }
            }
            b"tRNS" => has_trns = true,
            b"acTL" => {
                features.insert(FeatureId::AnimatedImage);
            }
            b"iCCP" => {
                features.insert(FeatureId::IccProfile);
            }
            b"eXIf" => {
                features.insert(FeatureId::ExifXmp);
                if exif_has_gps(payload) {
                    features.insert(FeatureId::GpsLocation);
                }
            }
            b"iTXt" | b"tEXt" | b"zTXt" => {
                if contains_ascii_ci(payload, b"xap/1.0")
                    || contains_ascii_ci(payload, b"x:xmpmeta")
                {
                    features.insert(FeatureId::ExifXmp);
                    let markers = scan_xmp_markers(payload);
                    if markers.motion {
                        features.insert(FeatureId::MotionPhoto);
                    }
                    if markers.ultra_hdr {
                        features.insert(FeatureId::UltraHdrGainmap);
                    }
                    if markers.proxdr {
                        features.insert(FeatureId::HdrGainmapProxdr);
                    }
                }
            }
            b"IEND" => break,
            _ => {}
        }
        let next = i.saturating_add(12).saturating_add(len);
        if next <= i || next > data.len() {
            break;
        }
        i = next;
    }
    if has_trns {
        features.insert(FeatureId::AlphaChannel);
    }
    if animation::png_is_animated(data) {
        features.insert(FeatureId::AnimatedImage);
    }
    features
}

fn scan_webp(data: &[u8]) -> BTreeSet<FeatureId> {
    let mut features = BTreeSet::new();
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return features;
    }
    let mut i = 12usize;
    let mut vp8x_flags = 0u8;
    let mut vp8x_seen = false;
    while i + 8 <= data.len() {
        let fourcc = &data[i..i + 4];
        let size =
            u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let start = i + 8;
        let end = start.saturating_add(size).min(data.len());
        let payload = &data[start..end];
        match fourcc {
            b"VP8X" => {
                vp8x_seen = true;
                if let Some(flags) = payload.first() {
                    vp8x_flags = *flags;
                }
            }
            b"ALPH" => {
                features.insert(FeatureId::AlphaChannel);
            }
            b"VP8L" => {
                // Lossless WebP без VP8X/ALPH: alpha_is_used — бит 28 заголовка VP8L
                // (сигнатура 0x2f, 14 бит width-1, 14 бит height-1, 1 бит alpha).
                if payload.len() >= 5 && payload[0] == 0x2f {
                    let bits = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
                    if bits & (1 << 28) != 0 {
                        features.insert(FeatureId::AlphaChannel);
                    }
                }
            }
            b"ICCP" => {
                features.insert(FeatureId::IccProfile);
            }
            b"EXIF" | b"XMP " => {
                features.insert(FeatureId::ExifXmp);
                if fourcc == b"EXIF" && exif_has_gps(payload) {
                    features.insert(FeatureId::GpsLocation);
                }
                let markers = scan_xmp_markers(payload);
                if markers.motion {
                    features.insert(FeatureId::MotionPhoto);
                }
                if markers.ultra_hdr {
                    features.insert(FeatureId::UltraHdrGainmap);
                }
                if markers.proxdr {
                    features.insert(FeatureId::HdrGainmapProxdr);
                }
            }
            _ => {}
        }
        let next = start.saturating_add(size).saturating_add(size & 1);
        if next <= i || next > data.len() {
            break;
        }
        i = next;
    }
    if vp8x_seen {
        // WebP VP8X flags: 0x20 ICC, 0x10 Alpha, 0x08 EXIF, 0x04 XMP, 0x02 Animation.
        if vp8x_flags & 0x20 != 0 {
            features.insert(FeatureId::IccProfile);
        }
        if vp8x_flags & 0x10 != 0 {
            features.insert(FeatureId::AlphaChannel);
        }
        if vp8x_flags & 0x0C != 0 {
            features.insert(FeatureId::ExifXmp);
        }
        if vp8x_flags & 0x02 != 0 || animation::webp_frame_count(data) > 1 {
            features.insert(FeatureId::AnimatedImage);
        }
    }
    features
}

/// Сканирует JPEG/PNG/GIF/WebP байты и возвращает найденные дополнения.
#[must_use]
pub fn detect_photo_features_bytes(data: &[u8]) -> BTreeSet<FeatureId> {
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0xD8 {
        scan_jpeg(data)
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        scan_png(data)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        let mut features = BTreeSet::new();
        if animation::gif_frame_count(data) > 1 {
            features.insert(FeatureId::AnimatedImage);
        }
        if animation::gif_has_transparency(data) {
            features.insert(FeatureId::AlphaChannel);
        }
        features
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        scan_webp(data)
    } else {
        BTreeSet::new()
    }
}

// JPEG XL: одиночный codestream (`FF 0A`) или контейнер с signature box
// `00 00 00 0C "JXL " 0D 0A 87 0A` (ISO 18181-2).
const JPEG_XL_RAW_SIGNATURE: &[u8] = &[0xFF, 0x0A];
const JPEG_XL_CONTAINER_SIGNATURE: &[u8] = b"\x00\x00\x00\x0CJXL \x0D\x0A\x87\x0A";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhotoContainerKind {
    Jpeg,
    Png,
    Gif,
    Webp,
    IsoBmff,
    Avif,
    Heif,
    Jxl,
    Raw,
    Unknown,
}

fn classify_photo_container(
    data: &[u8],
    path: &Path,
    format_hint: Option<&str>,
) -> PhotoContainerKind {
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0xD8 {
        return PhotoContainerKind::Jpeg;
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return PhotoContainerKind::Png;
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return PhotoContainerKind::Gif;
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return PhotoContainerKind::Webp;
    }
    if data.starts_with(JPEG_XL_RAW_SIGNATURE) || data.starts_with(JPEG_XL_CONTAINER_SIGNATURE) {
        return PhotoContainerKind::Jxl;
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let end = size.min(data.len()).max(12);
        let mut brands: Vec<&[u8]> = Vec::new();
        if end >= 12 {
            brands.push(&data[8..12]);
            let mut pos = 16usize;
            while pos + 4 <= end && pos + 4 <= data.len() {
                brands.push(&data[pos..pos + 4]);
                pos += 4;
            }
        }
        if brands
            .iter()
            .any(|brand| *brand == b"avif" || *brand == b"avis")
        {
            return PhotoContainerKind::Avif;
        }
        if brands.iter().any(|brand| {
            matches!(
                *brand,
                b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"heim" | b"heis"
            )
        }) {
            return PhotoContainerKind::Heif;
        }
        return PhotoContainerKind::IsoBmff;
    }
    let hint_value = format_hint
        .map(str::to_ascii_lowercase)
        .or_else(|| {
            path.extension()
                .and_then(|value| value.to_str())
                .map(str::to_ascii_lowercase)
        })
        .unwrap_or_default();
    let ext = hint_value.trim_start_matches('.');
    match ext {
        "jpg" | "jpeg" | "jpe" | "image/jpeg" => PhotoContainerKind::Jpeg,
        "png" | "image/png" => PhotoContainerKind::Png,
        "gif" | "image/gif" => PhotoContainerKind::Gif,
        "webp" | "image/webp" => PhotoContainerKind::Webp,
        "avif" | "avifs" | "image/avif" => PhotoContainerKind::Avif,
        "heic" | "heif" | "hif" | "image/heic" | "image/heif" => PhotoContainerKind::Heif,
        "jxl" | "image/jxl" => PhotoContainerKind::Jxl,
        "dng" | "cr2" | "cr3" | "crw" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "raf" | "orf"
        | "rw2" | "pef" | "srw" | "3fr" | "erf" | "kdc" | "mrw" | "x3f" | "iiq" | "raw" => {
            PhotoContainerKind::Raw
        }
        _ => PhotoContainerKind::Unknown,
    }
}

fn map_native_probe_error(error: shrink_native::NativeImageError, path: &Path) -> ImageError {
    use shrink_native::NativeImageError as N;
    match error {
        N::Unsupported(message) => ImageError::Unsupported(message),
        N::InvalidInput(message) | N::Decode(message) | N::TooLarge(message) => {
            ImageError::NativeDecode(format!("{}: {message}", path.display()))
        }
        N::Io(message) => ImageError::NativeDecode(format!("{}: {message}", path.display())),
    }
}

/// Проверяет GPSInfo в EXIF-payload HEIF (первые 4 байта — смещение к TIFF-заголовку).
fn heif_exif_has_gps(block: &[u8]) -> bool {
    if block.len() > 4 {
        let offset = u32::from_be_bytes([block[0], block[1], block[2], block[3]]) as usize;
        if let Some(start) = 4usize.checked_add(offset)
            && let Some(tail) = block.get(start..)
            && ifd0(tail).is_some()
        {
            return ifd0_has_gps_tag(tail);
        }
    }
    if ifd0(block).is_some() {
        return ifd0_has_gps_tag(block);
    }
    block.len() > 4 && ifd0(&block[4..]).is_some() && ifd0_has_gps_tag(&block[4..])
}

fn scan_raw_metadata_markers(data: &[u8], features: &mut BTreeSet<FeatureId>) {
    const RAW_SCAN_LIMIT: usize = 8 * 1024 * 1024;
    let slice = &data[..data.len().min(RAW_SCAN_LIMIT)];
    if slice.starts_with(b"II*\0") || slice.starts_with(b"MM\0*") {
        features.insert(FeatureId::ExifXmp);
        if ifd0_has_gps_tag(slice) {
            features.insert(FeatureId::GpsLocation);
        }
    }
    let mut start = 0usize;
    while let Some(rel) = slice[start..]
        .windows(6)
        .position(|window| window == b"Exif\0\0")
    {
        let pos = start + rel;
        features.insert(FeatureId::ExifXmp);
        let tail = &slice[pos..slice.len().min(pos + 65_536)];
        if ifd0_has_gps_tag(tail) {
            features.insert(FeatureId::GpsLocation);
        }
        start = pos + 6;
    }
    if contains_ascii_ci(slice, b"ICC_PROFILE") {
        features.insert(FeatureId::IccProfile);
    }
    if contains_ascii_ci(slice, b"x:xmpmeta") || contains_ascii_ci(slice, b"xap/1.0") {
        features.insert(FeatureId::ExifXmp);
        let markers = scan_xmp_markers(slice);
        if markers.motion {
            features.insert(FeatureId::MotionPhoto);
        }
        if markers.ultra_hdr {
            features.insert(FeatureId::UltraHdrGainmap);
        }
        if markers.proxdr {
            features.insert(FeatureId::HdrGainmapProxdr);
        }
    }
}

fn isobmff_is_animated(data: &[u8]) -> bool {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let end = size.min(data.len()).max(12);
        if end >= 12 {
            let mut pos = 8usize;
            while pos + 4 <= end && pos + 4 <= data.len() {
                let brand = &data[pos..pos + 4];
                if brand == b"avis" || brand == b"msf1" {
                    return true;
                }
                pos += 4;
            }
        }
    }
    let mut i = 0usize;
    while i + 8 <= data.len() {
        let size32 = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        let (header, size) = if size32 == 1 {
            if i + 16 > data.len() {
                break;
            }
            let large = u64::from_be_bytes([
                data[i + 8],
                data[i + 9],
                data[i + 10],
                data[i + 11],
                data[i + 12],
                data[i + 13],
                data[i + 14],
                data[i + 15],
            ]);
            let Ok(large) = usize::try_from(large) else {
                break;
            };
            (16usize, large)
        } else if size32 == 0 {
            (8usize, data.len() - i)
        } else {
            (8usize, size32)
        };
        if size < header {
            break;
        }
        if kind == b"moov" {
            return true;
        }
        let Some(next) = i.checked_add(size) else {
            break;
        };
        if next <= i || next > data.len() {
            break;
        }
        i = next;
    }
    false
}

/// Сводка probe фото для FFI/кэша дополнений (шаг 29).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoProbeReport {
    /// `jpeg|png|gif|webp|avif|heic/heif|jxl|isobmff|raw|unknown`.
    pub format: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub ultra_hdr: bool,
    pub decodable: bool,
    pub alpha: Option<bool>,
    pub bit_depth: Option<u8>,
    pub has_icc_profile: Option<bool>,
    pub auxiliary_images: Option<u32>,
    pub top_level_images: Option<u32>,
    pub features: BTreeSet<FeatureId>,
}

/// Читает файл (с лимитом размера) и определяет дополнения фото.
///
/// Для JPEG дополнительно подтверждает Ultra HDR через `is_uhdr_image`
/// (libultrahdr); для AVIF/HEIC — через libheif (альфа, ICC, EXIF/XMP/GPS,
/// gain map-маркеры, анимационная последовательность); для RAW — валидация
/// LibRaw + маркеры метаданных в начале файла (до 8 МиБ).
pub fn detect_photo_features(path: &Path) -> Result<BTreeSet<FeatureId>, ImageError> {
    detect_photo_features_hinted(path, None)
}

/// Как `detect_photo_features`, но с подсказкой формата (для путей без расширения,
/// например `/proc/self/fd/N` из `ParcelFileDescriptor`).
pub fn detect_photo_features_hinted(
    path: &Path,
    format_hint: Option<&str>,
) -> Result<BTreeSet<FeatureId>, ImageError> {
    Ok(probe_photo_features(path, format_hint)?.features)
}

/// Полный probe фото: формат/размеры/битность/альфа/ICC/aux + набор дополнений.
pub fn probe_photo_features(
    path: &Path,
    format_hint: Option<&str>,
) -> Result<PhotoProbeReport, ImageError> {
    let metadata = std::fs::metadata(path).map_err(|source| ImageError::Io {
        path: path.to_string_lossy().into_owned(),
        source,
    })?;
    if metadata.len() > MAX_SCAN_BYTES {
        return Err(ImageError::Validation(format!(
            "файл больше 512 МиБ — байтовый probe дополнений отклонён: {}",
            path.display()
        )));
    }
    let mut data = Vec::with_capacity(metadata.len() as usize);
    File::open(path)
        .and_then(|mut file| file.read_to_end(&mut data))
        .map_err(|source| ImageError::Io {
            path: path.to_string_lossy().into_owned(),
            source,
        })?;
    let kind = classify_photo_container(&data, path, format_hint);
    let mut features = detect_photo_features_bytes(&data);
    let format = match kind {
        PhotoContainerKind::Jpeg => "jpeg",
        PhotoContainerKind::Png => "png",
        PhotoContainerKind::Gif => "gif",
        PhotoContainerKind::Webp => "webp",
        PhotoContainerKind::Avif => "avif",
        PhotoContainerKind::Heif => "heic/heif",
        PhotoContainerKind::Jxl => "jxl",
        PhotoContainerKind::IsoBmff => "isobmff",
        PhotoContainerKind::Raw => "raw",
        PhotoContainerKind::Unknown => "unknown",
    }
    .to_owned();
    let mut report = PhotoProbeReport {
        format,
        width: None,
        height: None,
        ultra_hdr: false,
        decodable: kind != PhotoContainerKind::Unknown,
        alpha: None,
        bit_depth: None,
        has_icc_profile: None,
        auxiliary_images: None,
        top_level_images: None,
        features: BTreeSet::new(),
    };
    match kind {
        PhotoContainerKind::Jpeg => {
            if shrink_native::linked()
                && let Ok(probe) = shrink_native::probe_path(path)
                && probe.ultra_hdr
            {
                features.insert(FeatureId::UltraHdrGainmap);
                report.ultra_hdr = true;
            }
        }
        PhotoContainerKind::Png
        | PhotoContainerKind::Gif
        | PhotoContainerKind::Webp
        | PhotoContainerKind::Jxl
        | PhotoContainerKind::Unknown => {}
        PhotoContainerKind::Avif | PhotoContainerKind::Heif | PhotoContainerKind::IsoBmff => {
            if !shrink_native::linked() {
                return Err(map_native_probe_error(
                    shrink_native::NativeImageError::Unsupported(
                        "AVIF/HEIC probe требует слинкованных image-libs (libheif)".to_owned(),
                    ),
                    path,
                ));
            }
            let details = shrink_native::probe_heif_details(path)
                .map_err(|error| map_native_probe_error(error, path))?;
            report.width = Some(details.width);
            report.height = Some(details.height);
            report.alpha = Some(details.alpha);
            report.bit_depth = details.luma_bits_per_pixel;
            report.has_icc_profile = Some(details.has_raw_color_profile);
            report.auxiliary_images = Some(details.auxiliary_images);
            report.top_level_images = Some(details.top_level_images);
            if details.alpha {
                features.insert(FeatureId::AlphaChannel);
            }
            if details.has_raw_color_profile {
                features.insert(FeatureId::IccProfile);
            }
            for exif in &details.exif_blocks {
                features.insert(FeatureId::ExifXmp);
                if heif_exif_has_gps(exif) {
                    features.insert(FeatureId::GpsLocation);
                }
            }
            let mut markers = XmpMarkers::default();
            for xmp in &details.xmp_blocks {
                features.insert(FeatureId::ExifXmp);
                let parsed = scan_xmp_markers(xmp);
                markers.motion |= parsed.motion;
                markers.ultra_hdr |= parsed.ultra_hdr;
                markers.proxdr |= parsed.proxdr;
            }
            let head = &data[..data.len().min(8 * 1024 * 1024)];
            let raw_markers = scan_xmp_markers(head);
            markers.motion |= raw_markers.motion;
            markers.ultra_hdr |= raw_markers.ultra_hdr;
            markers.proxdr |= raw_markers.proxdr;
            if markers.motion {
                features.insert(FeatureId::MotionPhoto);
            }
            if markers.ultra_hdr {
                features.insert(FeatureId::UltraHdrGainmap);
                report.ultra_hdr = true;
            }
            if markers.proxdr {
                features.insert(FeatureId::HdrGainmapProxdr);
            }
            if isobmff_is_animated(&data) {
                features.insert(FeatureId::AnimatedImage);
            }
        }
        PhotoContainerKind::Raw => {
            let (width, height) = shrink_native::probe_raw_file(path)
                .map_err(|error| map_native_probe_error(error, path))?;
            report.width = Some(width);
            report.height = Some(height);
            scan_raw_metadata_markers(&data, &mut features);
        }
    }
    report.has_icc_profile = report
        .has_icc_profile
        .or_else(|| Some(features.contains(&FeatureId::IccProfile)));
    report.ultra_hdr = report.ultra_hdr || features.contains(&FeatureId::UltraHdrGainmap);
    report.features = features;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::FeatureId;

    fn app(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut seg = vec![0xFF, marker];
        let len = (payload.len() + 2) as u16;
        seg.extend_from_slice(&len.to_be_bytes());
        seg.extend_from_slice(payload);
        seg
    }

    fn jpeg_with(segments: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        for seg in segments {
            out.extend_from_slice(seg);
        }
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    /// Валидный минимальный EXIF (little-endian TIFF) с опциональным GPSInfo в IFD0.
    fn valid_exif(with_gps: bool) -> Vec<u8> {
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"II*\0");
        tiff.extend_from_slice(&8u32.to_le_bytes());
        if with_gps {
            // IFD0 (offset 8): 1 запись GPSInfo -> GPS IFD по смещению 26.
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&0x8825u16.to_le_bytes());
            tiff.extend_from_slice(&4u16.to_le_bytes()); // LONG
            tiff.extend_from_slice(&1u32.to_le_bytes());
            tiff.extend_from_slice(&26u32.to_le_bytes());
            tiff.extend_from_slice(&0u32.to_le_bytes()); // next IFD
            // GPS IFD (offset 26): 1 запись GPSLatitudeRef = "N".
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&1u16.to_le_bytes());
            tiff.extend_from_slice(&2u16.to_le_bytes()); // ASCII
            tiff.extend_from_slice(&2u32.to_le_bytes());
            tiff.extend_from_slice(b"N\0\0\0");
            tiff.extend_from_slice(&0u32.to_le_bytes());
        } else {
            // IFD0: тег ImageDescription (0x010E) ASCII inline.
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

    #[test]
    fn jpeg_xmp_gainmap_motion_and_metadata() {
        let xmp = b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta><rdf:Description hdrgm:Version=\"1.0\" GCamera:MicroVideo=\"1\" ProXDR=\"1\"/></x:xmpmeta>";
        let img = jpeg_with(&[
            app(0xE1, xmp),
            app(0xE2, b"ICC_PROFILE\0\x01\x01fake"),
            app(0xE1, &valid_exif(true)),
            app(0xED, b"Photoshop 3.0\0fake-iptc"),
        ]);
        let features = detect_photo_features_bytes(&img);
        for f in [
            FeatureId::ExifXmp,
            FeatureId::UltraHdrGainmap,
            FeatureId::HdrGainmapProxdr,
            FeatureId::MotionPhoto,
            FeatureId::IccProfile,
            FeatureId::GpsLocation,
        ] {
            assert!(features.contains(&f), "не найдено {f:?} в {features:?}");
        }

        // Без GPS-тега GPSLocation не появляется, ExifXmp остаётся.
        let plain_exif = jpeg_with(&[app(0xE1, &valid_exif(false))]);
        let pf = detect_photo_features_bytes(&plain_exif);
        assert!(pf.contains(&FeatureId::ExifXmp));
        assert!(!pf.contains(&FeatureId::GpsLocation));
    }

    #[test]
    fn exif_gps_strip_removes_only_gps_entry() {
        let exif = valid_exif(true);
        assert!(exif_has_gps(&exif));
        let stripped = strip_exif_gps(&exif).expect("GPS должен быть найден");
        assert_eq!(stripped.len(), exif.len());
        assert!(!exif_has_gps(&stripped));
        assert!(stripped.starts_with(b"Exif\0\0II*\0"));
        let img = jpeg_with(&[app(0xE1, &stripped)]);
        let features = detect_photo_features_bytes(&img);
        assert!(features.contains(&FeatureId::ExifXmp));
        assert!(!features.contains(&FeatureId::GpsLocation));
        assert!(strip_exif_gps(&valid_exif(false)).is_none());
    }

    #[test]
    fn motion_trailer_detected_after_eoi() {
        let mut mp4 = vec![0, 0, 0, 0x18];
        mp4.extend_from_slice(b"ftypmp42");
        mp4.extend_from_slice(&[0u8; 12]);
        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend_from_slice(&app(0xE2, b"MPF\0\x00\x01"));
        // Минимальный скан: SOS с пустыми данными, данные и EOI, затем встроенный MP4.
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        jpeg.extend_from_slice(&[0x12, 0x34]);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg.extend_from_slice(&mp4);
        let end = jpeg_main_end(&jpeg).expect("EOI должен найтись");
        assert_eq!(&jpeg[end..], mp4.as_slice());
        let tail = motion_trailer(&jpeg).expect("трейлер MP4");
        assert_eq!(tail, mp4.as_slice());
        let features = detect_photo_features_bytes(&jpeg);
        assert!(features.contains(&FeatureId::MotionPhoto));
        // Без MPF и XMP-маркеров трейлер сам по себе не считается Motion Photo.
        let mut plain = jpeg_with(&[]);
        plain.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02, 0x12, 0x34, 0xFF, 0xD9]);
        plain.extend_from_slice(&mp4);
        assert!(!detect_photo_features_bytes(&plain).contains(&FeatureId::MotionPhoto));
    }

    #[test]
    fn jpeg_plain_has_no_features() {
        let data = jpeg_with(&[app(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00")]);
        assert!(detect_photo_features_bytes(&data).is_empty());
    }

    #[test]
    fn png_alpha_apng_and_webp_vp8x_flags() {
        // PNG: signature + IHDR (RGBA, color type 6) + IEND.
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        png.extend_from_slice(&((ihdr.len() as u32).to_be_bytes()));
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&[0, 0, 0, 0]); // fake CRC
        png.extend_from_slice(&[0, 0, 0, 0]);
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0, 0, 0, 0]);
        let pf = detect_photo_features_bytes(&png);
        assert!(pf.contains(&FeatureId::AlphaChannel));
        assert!(!pf.contains(&FeatureId::AnimatedImage));

        // APNG: acTL-чанк перед IEND.
        let mut apng = png[..png.len() - 12].to_vec();
        let mut actl = Vec::new();
        actl.extend_from_slice(&1u32.to_be_bytes());
        actl.extend_from_slice(&0u32.to_be_bytes());
        apng.extend_from_slice(&(actl.len() as u32).to_be_bytes());
        apng.extend_from_slice(b"acTL");
        apng.extend_from_slice(&actl);
        apng.extend_from_slice(&[0, 0, 0, 0]);
        apng.extend_from_slice(&png[png.len() - 12..]);
        assert!(detect_photo_features_bytes(&apng).contains(&FeatureId::AnimatedImage));

        // WebP VP8X: flags ICC(0x20)|Alpha(0x10)|Animation(0x02).
        let mut webp = Vec::new();
        webp.extend_from_slice(b"RIFF");
        webp.extend_from_slice(&[0, 0, 0, 0]);
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(b"VP8X");
        webp.extend_from_slice(&10u32.to_le_bytes());
        webp.extend_from_slice(&[0x32, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let wf = detect_photo_features_bytes(&webp);
        assert!(wf.contains(&FeatureId::IccProfile));
        assert!(wf.contains(&FeatureId::AlphaChannel));
        assert!(wf.contains(&FeatureId::AnimatedImage));
    }
    #[test]
    fn webp_lossless_vp8l_alpha_bit_is_detected_without_vp8x() {
        // Минимальный VP8L-заголовок с alpha bit: 14 бит width-1, 14 бит height-1,
        // бит 28 = alpha_is_used (lossless WebP без VP8X/ALPH).
        let width_minus_1 = 31u32;
        let height_minus_1 = 23u32;
        let bits = width_minus_1 | (height_minus_1 << 14) | (1u32 << 28);
        let mut payload = vec![0x2f];
        payload.extend_from_slice(&bits.to_le_bytes());
        let mut webp = Vec::new();
        webp.extend_from_slice(b"RIFF");
        webp.extend_from_slice(&[0, 0, 0, 0]);
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(b"VP8L");
        webp.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        webp.extend_from_slice(&payload);
        let features = detect_photo_features_bytes(&webp);
        assert!(
            features.contains(&FeatureId::AlphaChannel),
            "VP8L alpha bit потерян: {features:?}"
        );
        // Бит alpha=0 → без AlphaChannel.
        let opaque_bits = width_minus_1 | (height_minus_1 << 14);
        let mut opaque_payload = vec![0x2f];
        opaque_payload.extend_from_slice(&opaque_bits.to_le_bytes());
        let mut opaque = Vec::new();
        opaque.extend_from_slice(b"RIFF");
        opaque.extend_from_slice(&[0, 0, 0, 0]);
        opaque.extend_from_slice(b"WEBP");
        opaque.extend_from_slice(b"VP8L");
        opaque.extend_from_slice(&(opaque_payload.len() as u32).to_le_bytes());
        opaque.extend_from_slice(&opaque_payload);
        assert!(!detect_photo_features_bytes(&opaque).contains(&FeatureId::AlphaChannel));
    }

    #[test]
    fn heif_exif_gps_and_isobmff_animation_scanners() {
        let exif_with_gps = valid_exif(true);
        let tiff = &exif_with_gps[6..];
        let mut heif_block = 0u32.to_be_bytes().to_vec();
        heif_block.extend_from_slice(tiff);
        assert!(heif_exif_has_gps(&heif_block));
        let exif_no_gps = valid_exif(false);
        let mut heif_no_gps = 0u32.to_be_bytes().to_vec();
        heif_no_gps.extend_from_slice(&exif_no_gps[6..]);
        assert!(!heif_exif_has_gps(&heif_no_gps));

        let avis = b"\x00\x00\x00\x10ftypavis\x00\x00\x00\x00".to_vec();
        assert!(isobmff_is_animated(&avis));
        let mut avif = b"\x00\x00\x00\x10ftypavif\x00\x00\x00\x00".to_vec();
        avif.extend_from_slice(b"\x00\x00\x00\x08moov");
        assert!(isobmff_is_animated(&avif));
        let still_avif = b"\x00\x00\x00\x10ftypavif\x00\x00\x00\x00";
        assert!(!isobmff_is_animated(still_avif));
    }

    #[test]
    fn jxl_codestream_and_container_probe_as_jxl() {
        let dir = tempfile::tempdir().unwrap();
        // Raw JPEG XL codestream начинается с FF 0A.
        let raw = dir.path().join("codestream.bin");
        std::fs::write(&raw, [0xFF, 0x0A, 0, 0, 0, 0]).unwrap();
        let report = probe_photo_features(&raw, None).unwrap();
        assert_eq!(report.format, "jxl");
        assert!(report.decodable);
        assert!(report.width.is_none());

        // Контейнер ISO BMFF JXL signature box.
        let container = dir.path().join("image.jxl");
        let mut bytes = b"\x00\x00\x00\x0CJXL \x0D\x0A\x87\x0A".to_vec();
        bytes.extend_from_slice(b"\x00\x00\x00\x10ftypjxl \x00\x00\x00\x00");
        std::fs::write(&container, &bytes).unwrap();
        let report = probe_photo_features(&container, None).unwrap();
        assert_eq!(report.format, "jxl");
        assert!(report.decodable);

        // Подсказка для fd без расширения (например, image/jxl) — тот же формат.
        let fd_like = dir.path().join("fd7");
        std::fs::write(&fd_like, [0xFF, 0x0A, 1, 2]).unwrap();
        let report = probe_photo_features(&fd_like, Some("image/jxl")).unwrap();
        assert_eq!(report.format, "jxl");
        assert!(report.decodable);
    }

    #[test]
    fn raw_metadata_markers_detect_icc_exif_gps_and_xmp() {
        let mut bytes = b"ICC_PROFILE\0fake".to_vec();
        bytes.extend_from_slice(&valid_exif(true));
        bytes.extend_from_slice(b"<x:xmpmeta hdrgm:Version=\"1.0\" GCamera:MotionPhoto=\"1\"/>");
        let mut features = BTreeSet::new();
        scan_raw_metadata_markers(&bytes, &mut features);
        assert!(features.contains(&FeatureId::IccProfile));
        assert!(features.contains(&FeatureId::ExifXmp));
        assert!(features.contains(&FeatureId::GpsLocation));
        assert!(features.contains(&FeatureId::MotionPhoto));
        assert!(features.contains(&FeatureId::UltraHdrGainmap));
    }
}
