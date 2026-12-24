//! Микророгоны для калибровки прогноза (шаг 18): генерация синтетического
//! корпуса и реальный пробный encode тем же путём (`shrink-image`/`shrink-video`).

use std::path::Path;
use std::process::Command;

use shrink_core::model::{PhotoSettings, VideoSettings};

use crate::calibration::CalibrationError;

fn process_error(context: &str, output: &std::process::Output) -> CalibrationError {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail: Vec<&str> = stderr
        .lines()
        .filter(|l| !l.trim().is_empty())
        .rev()
        .take(4)
        .collect();
    let detail = tail.into_iter().rev().collect::<Vec<_>>().join(" | ");
    CalibrationError::Process(format!(
        "{context}: код {:?}: {detail}",
        output.status.code()
    ))
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<(), CalibrationError> {
    let output = Command::new(ffmpeg).args(args).output()?;
    if !output.status.success() {
        return Err(process_error("ffmpeg", &output));
    }
    Ok(())
}

fn path_str(path: &Path) -> Result<&str, CalibrationError> {
    path.to_str()
        .ok_or_else(|| CalibrationError::Invalid(format!("путь не UTF-8: {}", path.display())))
}

/// Создаёт фото-фикстуру из `lavfi`-фильтра (PNG, один кадр).
pub fn generate_photo_fixture(
    ffmpeg: &Path,
    filter: &str,
    output: &Path,
) -> Result<(), CalibrationError> {
    let args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-y".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-i".to_owned(),
        filter.to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        path_str(output)?.to_owned(),
    ];
    run_ffmpeg(ffmpeg, &args)
}

/// Создаёт короткий видео-фрагмент (H.264 ultrafast) из `lavfi`-фильтра.
pub fn generate_video_fixture(
    ffmpeg: &Path,
    filter: &str,
    seconds: f64,
    hdr10: bool,
    with_audio: bool,
    output: &Path,
) -> Result<(), CalibrationError> {
    let mut args = vec![
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-y".to_owned(),
        "-f".to_owned(),
        "lavfi".to_owned(),
        "-i".to_owned(),
        filter.to_owned(),
    ];
    if with_audio {
        args.extend([
            "-f".to_owned(),
            "lavfi".to_owned(),
            "-i".to_owned(),
            "sine=frequency=440".to_owned(),
        ]);
    }
    args.extend([
        "-t".to_owned(),
        format!("{seconds:.2}"),
        "-c:v".to_owned(),
        "libx264".to_owned(),
        "-preset".to_owned(),
        "ultrafast".to_owned(),
        "-pix_fmt".to_owned(),
        if hdr10 { "yuv420p10le" } else { "yuv420p" }.to_owned(),
    ]);
    if hdr10 {
        args.extend([
            "-x264-params".to_owned(),
            "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc".to_owned(),
            "-color_range".to_owned(),
            "tv".to_owned(),
            "-color_primaries".to_owned(),
            "bt2020".to_owned(),
            "-color_trc".to_owned(),
            "smpte2084".to_owned(),
            "-colorspace".to_owned(),
            "bt2020nc".to_owned(),
        ]);
    }
    if with_audio {
        args.extend(["-c:a".to_owned(), "aac".to_owned(), "-shortest".to_owned()]);
    }
    args.push(path_str(output)?.to_owned());
    run_ffmpeg(ffmpeg, &args)
}

/// Пробный encode фото тем же путём `shrink_image::convert_photo`; возвращает размер результата.
pub fn convert_photo_sample(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &PhotoSettings,
    threads: u32,
) -> Result<u64, CalibrationError> {
    let result = shrink_image::convert_photo(ffmpeg, input, output, settings, threads)
        .map_err(|error| CalibrationError::Process(format!("shrink-image: {error}")))?;
    Ok(result.bytes)
}

/// Пробный encode видео-фрагмента тем же путём `shrink_video::convert_video`; возвращает размер.
pub fn convert_video_sample(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
    threads: u32,
) -> Result<u64, CalibrationError> {
    let options = shrink_video::VideoRunOptions {
        threads: threads.max(1),
        input_width: 320,
        input_height: 240,
        ..shrink_video::VideoRunOptions::default()
    };
    let result = shrink_video::convert_video(ffmpeg, input, output, settings, &options)
        .map_err(|error| CalibrationError::Process(format!("shrink-video: {error}")))?;
    Ok(result.bytes)
}
