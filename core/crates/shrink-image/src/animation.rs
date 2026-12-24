//! Подсчёт кадров анимаций (GIF/APNG/WebP) без внешних зависимостей.
//!
//! Используется детектором дополнений `features`: >1 кадра → `FeatureId::AnimatedImage`.
//! Парсеры устойчивы к обрезанным данным (возвращают то, что успели насчитать/0).

fn skip_sub_blocks(data: &[u8], mut i: usize) -> usize {
    while i < data.len() {
        let size = data[i] as usize;
        i += 1;
        if size == 0 {
            return i;
        }
        i = i.saturating_add(size);
    }
    data.len()
}

/// Есть ли в GIF прозрачность (Graphic Control Extension, флаг transparent color).
#[must_use]
pub fn gif_has_transparency(data: &[u8]) -> bool {
    if data.len() < 13 || !(data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) {
        return false;
    }
    let mut i = 13usize;
    let packed = data[10];
    if packed & 0x80 != 0 {
        i = i.saturating_add(3 * (1usize << ((packed & 0x07) + 1)));
    }
    while i < data.len() {
        match data[i] {
            0x21 => {
                if i + 2 > data.len() {
                    break;
                }
                let label = data[i + 1];
                let sub = i + 2;
                if label == 0xF9
                    && sub + 1 < data.len()
                    && data[sub] >= 4
                    && data[sub + 1] & 0x01 != 0
                {
                    return true;
                }
                i = skip_sub_blocks(data, sub);
            }
            0x2C => {
                if i + 10 > data.len() {
                    break;
                }
                let local_packed = data[i + 9];
                i += 10;
                if local_packed & 0x80 != 0 {
                    i = i.saturating_add(3 * (1usize << ((local_packed & 0x07) + 1)));
                }
                if i >= data.len() {
                    break;
                }
                i += 1;
                i = skip_sub_blocks(data, i);
            }
            0x3B => break,
            _ => i += 1,
        }
    }
    false
}

/// Число кадров GIF (по дескрипторам изображений `0x2C`).
#[must_use]
pub fn gif_frame_count(data: &[u8]) -> u32 {
    if data.len() < 13 || !(data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")) {
        return 0;
    }
    let mut i = 13usize;
    let packed = data[10];
    if packed & 0x80 != 0 {
        i = i.saturating_add(3 * (1usize << ((packed & 0x07) + 1)));
    }
    let mut frames = 0u32;
    while i < data.len() {
        match data[i] {
            0x2C => {
                // Image descriptor: 10 байт, опциональная локальная палитра, LZW-данные.
                if i + 10 > data.len() {
                    break;
                }
                let local_packed = data[i + 9];
                i += 10;
                if local_packed & 0x80 != 0 {
                    i = i.saturating_add(3 * (1usize << ((local_packed & 0x07) + 1)));
                }
                if i >= data.len() {
                    break;
                }
                i += 1; // LZW minimum code size
                i = skip_sub_blocks(data, i);
                frames = frames.saturating_add(1);
            }
            0x21 => {
                // Extension: 0x21 + label + под-блоки.
                if i + 2 > data.len() {
                    break;
                }
                i = skip_sub_blocks(data, i + 2);
            }
            0x3B => break, // trailer
            _ => i += 1,
        }
    }
    frames
}

/// Анимированный PNG (APNG): есть `acTL` или более одного `fcTL`.
#[must_use]
pub fn png_is_animated(data: &[u8]) -> bool {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return false;
    }
    let mut i = 8usize;
    let mut frames = 0u32;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        if kind == b"acTL" {
            return true;
        }
        if kind == b"fcTL" {
            frames = frames.saturating_add(1);
        }
        if kind == b"IEND" {
            break;
        }
        let next = i.saturating_add(12).saturating_add(len);
        if next <= i || next > data.len() {
            break;
        }
        i = next;
    }
    frames > 1
}

/// Число кадров анимации WebP (`ANMF`-чанки) или 1 для статичного WebP.
#[must_use]
pub fn webp_frame_count(data: &[u8]) -> u32 {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return 0;
    }
    let mut i = 12usize;
    let mut frames = 0u32;
    while i + 8 <= data.len() {
        let fourcc = &data[i..i + 4];
        let size =
            u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let start = i + 8;
        if fourcc == b"ANMF" {
            frames = frames.saturating_add(1);
        }
        let next = start.saturating_add(size).saturating_add(size & 1);
        if next <= i || next > data.len() {
            break;
        }
        i = next;
    }
    if frames > 0 { frames } else { 1 }
}
