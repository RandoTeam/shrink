//! Метрики качества «до/после» (шаг 44): PSNR/SSIM по кадру, декодированному
//! FFmpeg в PPM (P6), без shell и без сторонних библиотек.
//!
//! Используется UI сравнения через FFI `compare_metrics`: для фото — первый кадр
//! изображения, для видео — первый кадр клипа (одинаковые размеры обязательны;
//! при ресайзе с другой геометрией возвращается явная ошибка валидации).

use std::path::Path;
use std::process::Stdio;

use serde::Serialize;

use crate::ImageError;
use shrink_exec::{ExecError, program_command};

const MAX_DIM_DEFAULT: u32 = 640;
const SSIM_WINDOW: usize = 8;
const MAX_DIM_LIMIT: u32 = 2048;

#[derive(Debug, Clone, PartialEq)]
pub struct PpmFrame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FrameMetrics {
    pub width: u32,
    pub height: u32,
    /// `null` для идентичных кадров (PSNR = ∞).
    pub psnr_db: Option<f64>,
    pub ssim: f64,
    pub mean_abs_diff: f64,
    pub identical: bool,
    pub compared_pixels: u64,
}

fn next_token<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    loop {
        while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
            *pos += 1;
        }
        if *pos < bytes.len() && bytes[*pos] == b'#' {
            while *pos < bytes.len() && bytes[*pos] != b'\n' {
                *pos += 1;
            }
        } else {
            break;
        }
    }
    if *pos >= bytes.len() {
        return None;
    }
    let start = *pos;
    while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    Some(&bytes[start..*pos])
}

/// Парсит бинарный PPM (P6, maxval 255).
#[must_use]
pub fn parse_ppm(bytes: &[u8]) -> Option<PpmFrame> {
    let mut pos = 0usize;
    let magic = next_token(bytes, &mut pos)?;
    if magic != b"P6" {
        return None;
    }
    let width: u32 = std::str::from_utf8(next_token(bytes, &mut pos)?)
        .ok()?
        .parse()
        .ok()?;
    let height: u32 = std::str::from_utf8(next_token(bytes, &mut pos)?)
        .ok()?
        .parse()
        .ok()?;
    let maxval: u32 = std::str::from_utf8(next_token(bytes, &mut pos)?)
        .ok()?
        .parse()
        .ok()?;
    if maxval != 255 || width == 0 || height == 0 {
        return None;
    }
    // После maxval по спецификации идёт ровно один whitespace-байт.
    if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return None;
    }
    pos += 1;
    let expected = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(3)?;
    let payload = bytes.get(pos..pos.checked_add(expected)?)?;
    Some(PpmFrame {
        width,
        height,
        rgb: payload.to_vec(),
    })
}

#[allow(clippy::many_single_char_names)]
fn ssim_luma(a: &PpmFrame, b: &PpmFrame) -> f64 {
    let w = a.width as usize;
    let h = a.height as usize;
    let n = w * h;
    let mut la = Vec::with_capacity(n);
    let mut lb = Vec::with_capacity(n);
    for i in 0..n {
        let r = f64::from(a.rgb[i * 3]);
        let g = f64::from(a.rgb[i * 3 + 1]);
        let bl = f64::from(a.rgb[i * 3 + 2]);
        la.push(0.299 * r + 0.587 * g + 0.114 * bl);
        let r2 = f64::from(b.rgb[i * 3]);
        let g2 = f64::from(b.rgb[i * 3 + 1]);
        let b2 = f64::from(b.rgb[i * 3 + 2]);
        lb.push(0.299 * r2 + 0.587 * g2 + 0.114 * b2);
    }
    let c1 = (0.01_f64 * 255.0).powi(2);
    let c2 = (0.03_f64 * 255.0).powi(2);
    let mut sum = 0.0;
    let mut count = 0usize;
    let mut y = 0usize;
    while y < h {
        let bh = window_len(y, h);
        let mut x = 0usize;
        while x < w {
            let bw = window_len(x, w);
            let len = (bw * bh) as f64;
            let mut mean_a = 0.0;
            let mut mean_b = 0.0;
            for yy in y..y + bh {
                for xx in x..x + bw {
                    let idx = yy * w + xx;
                    mean_a += la[idx];
                    mean_b += lb[idx];
                }
            }
            mean_a /= len;
            mean_b /= len;
            let mut var_a = 0.0;
            let mut var_b = 0.0;
            let mut cov = 0.0;
            for yy in y..y + bh {
                for xx in x..x + bw {
                    let idx = yy * w + xx;
                    let da = la[idx] - mean_a;
                    let db = lb[idx] - mean_b;
                    var_a += da * da;
                    var_b += db * db;
                    cov += da * db;
                }
            }
            var_a /= len;
            var_b /= len;
            cov /= len;
            let numerator = (2.0 * mean_a * mean_b + c1) * (2.0 * cov + c2);
            let denominator = (mean_a * mean_a + mean_b * mean_b + c1) * (var_a + var_b + c2);
            if denominator > 0.0 {
                sum += numerator / denominator;
                count += 1;
            }
            x += SSIM_WINDOW;
        }
        y += SSIM_WINDOW;
    }
    if count == 0 { 1.0 } else { sum / count as f64 }
}

fn window_len(start: usize, total: usize) -> usize {
    (total - start).min(SSIM_WINDOW)
}

/// Считает PSNR/SSIM/MAD покадрово для RGB24-кадров одинакового размера.
#[allow(clippy::many_single_char_names)]
pub fn compute_metrics(a: &PpmFrame, b: &PpmFrame) -> Result<FrameMetrics, ImageError> {
    if a.width != b.width || a.height != b.height {
        return Err(ImageError::Validation(format!(
            "кадры разного размера: {}x{} и {}x{}",
            a.width, a.height, b.width, b.height
        )));
    }
    let pixels = u64::from(a.width) * u64::from(a.height);
    if a.rgb.len() != b.rgb.len() || a.rgb.is_empty() {
        return Err(ImageError::Validation(
            "некорректный размер RGB-буфера кадра".to_owned(),
        ));
    }
    let identical = a.rgb == b.rgb;
    if identical {
        return Ok(FrameMetrics {
            width: a.width,
            height: a.height,
            psnr_db: None,
            ssim: 1.0,
            mean_abs_diff: 0.0,
            identical: true,
            compared_pixels: pixels,
        });
    }
    let mut sum_sq = 0.0_f64;
    let mut sum_abs = 0.0_f64;
    for (x, y) in a.rgb.iter().zip(b.rgb.iter()) {
        let d = f64::from(*x) - f64::from(*y);
        sum_sq += d * d;
        sum_abs += d.abs();
    }
    let len = a.rgb.len() as f64;
    let mse = sum_sq / len;
    let psnr_db = if mse <= f64::EPSILON {
        None
    } else {
        Some(10.0 * ((255.0_f64 * 255.0_f64) / mse).log10())
    };
    let ssim = ssim_luma(a, b).clamp(-1.0, 1.0);
    Ok(FrameMetrics {
        width: a.width,
        height: a.height,
        psnr_db,
        ssim,
        mean_abs_diff: sum_abs / len,
        identical: false,
        compared_pixels: pixels,
    })
}

fn decode_frame(
    ffmpeg: &Path,
    input: &Path,
    width: Option<(u32, u32)>,
    max_dim: u32,
) -> Result<PpmFrame, ImageError> {
    let max_dim = max_dim.clamp(64, MAX_DIM_LIMIT);
    let filter = if let Some((w, h)) = width {
        format!("scale={w}:{h}:flags=lanczos")
    } else {
        format!("scale='min({max_dim},iw)':-2:flags=lanczos")
    };
    let args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-i".to_owned(),
        input.to_string_lossy().into_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        "-vf".to_owned(),
        filter,
        "-f".to_owned(),
        "image2pipe".to_owned(),
        "-vcodec".to_owned(),
        "ppm".to_owned(),
        "-".to_owned(),
    ];
    let output = program_command(ffmpeg)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| ImageError::Exec(ExecError::Spawn(error)))?;
    if !output.status.success() {
        return Err(ImageError::Process {
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    if output.stdout.is_empty() {
        return Err(ImageError::EmptyOutput(
            input.to_string_lossy().into_owned(),
        ));
    }
    parse_ppm(&output.stdout)
        .ok_or_else(|| ImageError::EmptyOutput(format!("PPM-кадр {}", input.display())))
}

/// Декодирует первые кадры двух файлов через FFmpeg и считает метрики.
///
/// `width_height`: принудительный общий размер кадра; иначе оба кадра масштабируются
/// до `max_dim` по ширине с сохранением пропорций (разные пропорции → ошибка).
pub fn compare_files(
    ffmpeg: &Path,
    input_a: &Path,
    input_b: &Path,
    width_height: Option<(u32, u32)>,
    max_dim: u32,
) -> Result<FrameMetrics, ImageError> {
    let a = decode_frame(ffmpeg, input_a, width_height, max_dim)?;
    let b = decode_frame(ffmpeg, input_b, width_height, max_dim)?;
    compute_metrics(&a, &b)
}

#[must_use]
pub fn default_max_dim() -> u32 {
    MAX_DIM_DEFAULT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u32, height: u32, r: u8, g: u8, b: u8) -> PpmFrame {
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for _ in 0..width * height {
            rgb.extend_from_slice(&[r, g, b]);
        }
        PpmFrame { width, height, rgb }
    }

    fn pattern(width: u32, height: u32, seed: u8) -> PpmFrame {
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height {
            for x in 0..width {
                let v = ((x * 7 + y * 13 + u32::from(seed)) % 251) as u8;
                rgb.extend_from_slice(&[v, v.wrapping_mul(3), 255 - v]);
            }
        }
        PpmFrame { width, height, rgb }
    }

    #[test]
    fn parse_ppm_handles_header_whitespace_comments_and_payload() {
        let mut data = b"P6\n# comment\n2 1\n255\n".to_vec();
        data.extend_from_slice(&[1, 2, 3, 250, 251, 252]);
        let frame = parse_ppm(&data).expect("PPM");
        assert_eq!(frame.width, 2);
        assert_eq!(frame.height, 1);
        assert_eq!(frame.rgb.len(), 6);
        assert_eq!(frame.rgb[5], 252);
        assert!(parse_ppm(b"P5\n2 1\n255\nxx").is_none());
        assert!(parse_ppm(b"P6\n0 1\n255\n").is_none());
        assert!(parse_ppm(b"P6\n2 1\n255\nshort").is_none());
        assert!(parse_ppm(b"").is_none());
    }

    #[test]
    fn identical_frames_have_ssim_one_and_infinite_psnr() {
        let a = pattern(32, 24, 3);
        let metrics = compute_metrics(&a, &a.clone()).expect("metrics");
        assert!(metrics.identical);
        assert_eq!(metrics.ssim, 1.0);
        assert_eq!(metrics.psnr_db, None);
        assert_eq!(metrics.mean_abs_diff, 0.0);
        assert_eq!(metrics.compared_pixels, 32 * 24);
    }

    #[test]
    fn constant_difference_matches_psnr_formula_and_differs_in_ssim() {
        let a = frame(16, 16, 100, 100, 100);
        let b = frame(16, 16, 110, 110, 110);
        let metrics = compute_metrics(&a, &b).expect("metrics");
        assert!(!metrics.identical);
        let expected_psnr = 10.0 * (255.0_f64.powi(2) / 100.0).log10();
        assert!((metrics.psnr_db.unwrap_or(0.0) - expected_psnr).abs() < 1e-9);
        assert_eq!(metrics.mean_abs_diff, 10.0);
        assert!(metrics.ssim < 1.0 && metrics.ssim > 0.9);
        let black = frame(16, 16, 0, 0, 0);
        let white = frame(16, 16, 255, 255, 255);
        let extreme = compute_metrics(&black, &white).expect("metrics");
        assert!(extreme.psnr_db.unwrap_or(100.0) < 0.01);
        assert!(extreme.ssim < 0.1);
    }

    #[test]
    fn noise_reduces_ssim_and_psnr_monotonically() {
        let a = pattern(32, 24, 1);
        let mut mild = a.clone();
        for (i, value) in mild.rgb.iter_mut().enumerate() {
            if i % 7 == 0 {
                *value = value.wrapping_add(5);
            }
        }
        let mut strong = a.clone();
        for (i, value) in strong.rgb.iter_mut().enumerate() {
            if i % 7 == 0 {
                *value = value.wrapping_add(80);
            }
        }
        let m1 = compute_metrics(&a, &mild).expect("mild");
        let m2 = compute_metrics(&a, &strong).expect("strong");
        assert!(m1.ssim > m2.ssim, "{} {}", m1.ssim, m2.ssim);
        assert!(m1.psnr_db.unwrap_or(0.0) > m2.psnr_db.unwrap_or(0.0));
        assert!(m1.mean_abs_diff < m2.mean_abs_diff);
    }

    #[test]
    fn dimension_mismatch_is_validation_error() {
        let a = pattern(32, 24, 1);
        let b = pattern(16, 24, 1);
        let err = compute_metrics(&a, &b).expect_err("должна быть ошибка размеров");
        assert!(matches!(err, ImageError::Validation(_)), "{err:?}");
        assert_eq!(default_max_dim(), MAX_DIM_DEFAULT);
    }
}
