//! Post-probe проверка видео-результата через ffprobe (JSON), без shell.
//!
//! Подтверждает: кодек `av1`, ожидаемую битность/pix_fmt, разрешение (сохранено
//! или соответствует ресайзу), ненулевое число кадров, длительность, аудио
//! (copy/Opus/AAC, многодорожечность), субтитры/главы (MKV/MP4), цветовые теги
//! и контейнер. Ошибки типизированы `VideoError::Verification`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use shrink_core::model::{AudioCodec, BitDepth, Container, VideoSettings};
use shrink_core::{FeatureId, FeaturePlan};

use crate::VideoError;
use crate::features::{detect_video_features, outcome_of, plan_video, verify_plan_output};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VideoProbe {
    pub format_name: Option<String>,
    pub duration_s: Option<f64>,
    pub video_streams: usize,
    pub video_stream_index: Option<u32>,
    pub video_codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pix_fmt: Option<String>,
    pub frame_count: u64,
    pub color_range: Option<String>,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    pub color_primaries: Option<String>,
    pub video_side_data_types: Vec<String>,
    pub spherical_projection: Option<String>,
    pub video_tags: BTreeMap<String, String>,
    pub cover_stream_indices: Vec<u32>,
    pub audio_stream_indices: Vec<u32>,
    pub audio_codecs: Vec<String>,
    pub audio_channels: Vec<u32>,
    pub audio_layouts: Vec<String>,
    pub subtitle_stream_indices: Vec<u32>,
    pub subtitle_codecs: Vec<String>,
    pub chapters: usize,
}

#[derive(Debug, Deserialize)]
struct RawDisposition {
    #[serde(default)]
    attached_pic: Option<u8>,
}

#[derive(Debug, Deserialize)]
struct RawSideData {
    #[serde(default)]
    side_data_type: Option<String>,
    #[serde(default)]
    projection: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawStream {
    #[serde(default)]
    index: Option<u32>,
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    pix_fmt: Option<String>,
    #[serde(default)]
    nb_read_packets: Option<String>,
    #[serde(default)]
    nb_frames: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    color_range: Option<String>,
    #[serde(default)]
    color_space: Option<String>,
    #[serde(default)]
    color_transfer: Option<String>,
    #[serde(default)]
    color_primaries: Option<String>,
    #[serde(default)]
    channels: Option<u32>,
    #[serde(default)]
    channel_layout: Option<String>,
    #[serde(default)]
    disposition: Option<RawDisposition>,
    #[serde(default)]
    side_data_list: Option<Vec<RawSideData>>,
    #[serde(default)]
    tags: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct RawFormat {
    #[serde(default)]
    format_name: Option<String>,
    #[serde(default)]
    duration: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawProbe {
    #[serde(default)]
    streams: Vec<RawStream>,
    #[serde(default)]
    format: Option<RawFormat>,
    #[serde(default)]
    chapters: Option<Vec<serde_json::Value>>,
}

fn parse_opt_f64(value: Option<&str>) -> Option<f64> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() || trimmed == "N/A" {
            None
        } else {
            trimmed.parse::<f64>().ok()
        }
    })
}

fn parse_count(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn wanted_pix_fmt(bit_depth: BitDepth) -> &'static str {
    match bit_depth {
        BitDepth::Ten => "yuv420p10le",
        BitDepth::Eight => "yuv420p",
    }
}

fn container_matches(container: Container, format_name: Option<&str>) -> bool {
    let Some(format_name) = format_name else {
        return false;
    };
    let lower = format_name.to_ascii_lowercase();
    match container {
        Container::Mp4 => lower.contains("mp4") || lower.contains("mov"),
        Container::Mkv => lower.contains("matroska"),
        Container::Webm => lower.contains("webm"),
    }
}

/// Ищет ffprobe рядом с ffmpeg (тот же каталог; на Android — `libffprobe.so`),
/// учитывает `SHRINK_FFPROBE`, иначе возвращает `ffprobe` из PATH.
#[must_use]
pub fn resolve_ffprobe(ffmpeg: &Path) -> PathBuf {
    if let Some(explicit) = std::env::var_os("SHRINK_FFPROBE")
        && !explicit.is_empty()
    {
        return PathBuf::from(explicit);
    }
    if let Some(parent) = ffmpeg.parent()
        && !parent.as_os_str().is_empty()
    {
        for name in ["ffprobe", "libffprobe.so"] {
            let candidate = parent.join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("ffprobe")
}

/// Запускает ffprobe JSON и возвращает разобранную сводку по файлу.
pub fn probe_video(ffprobe: &Path, path: &Path) -> Result<VideoProbe, VideoError> {
    let output = shrink_exec::program_command(ffprobe)
        .args([
            "-v",
            "error",
            "-count_packets",
            "-show_format",
            "-show_streams",
            "-show_chapters",
            "-print_format",
            "json",
        ])
        .arg(path)
        .output()
        .map_err(|source| {
            VideoError::Verification(format!(
                "не удалось запустить ffprobe {}: {source}",
                ffprobe.display()
            ))
        })?;
    if !output.status.success() {
        return Err(VideoError::Verification(format!(
            "ffprobe не смог разобрать {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let raw: RawProbe = serde_json::from_slice(&output.stdout).map_err(|error| {
        VideoError::Verification(format!(
            "ffprobe вернул некорректный JSON для {}: {error}",
            path.display()
        ))
    })?;
    let mut probe = VideoProbe {
        format_name: raw.format.as_ref().and_then(|f| f.format_name.clone()),
        duration_s: raw
            .format
            .as_ref()
            .and_then(|f| parse_opt_f64(f.duration.as_deref())),
        chapters: raw.chapters.as_ref().map_or(0, Vec::len),
        ..VideoProbe::default()
    };
    for stream in &raw.streams {
        let stream_index = stream.index.unwrap_or(0);
        match stream.codec_type.as_deref() {
            Some("video") => {
                let attached_pic = stream
                    .disposition
                    .as_ref()
                    .and_then(|d| d.attached_pic)
                    .unwrap_or(0)
                    != 0;
                if attached_pic {
                    probe.cover_stream_indices.push(stream_index);
                    continue;
                }
                probe.video_streams += 1;
                if probe.video_codec.is_none() {
                    probe.video_stream_index = Some(stream_index);
                    probe.video_codec.clone_from(&stream.codec_name);
                    probe.width = stream.width;
                    probe.height = stream.height;
                    probe.pix_fmt.clone_from(&stream.pix_fmt);
                    let read_packets = parse_count(stream.nb_read_packets.as_deref());
                    probe.frame_count = if read_packets > 0 {
                        read_packets
                    } else {
                        parse_count(stream.nb_frames.as_deref())
                    };
                    probe.color_range.clone_from(&stream.color_range);
                    probe.color_space.clone_from(&stream.color_space);
                    probe.color_transfer.clone_from(&stream.color_transfer);
                    probe.color_primaries.clone_from(&stream.color_primaries);
                    if let Some(side_data) = &stream.side_data_list {
                        for entry in side_data {
                            if let Some(kind) = &entry.side_data_type {
                                probe.video_side_data_types.push(kind.clone());
                                if kind.to_ascii_lowercase().contains("spherical")
                                    && probe.spherical_projection.is_none()
                                {
                                    probe.spherical_projection.clone_from(&entry.projection);
                                }
                            }
                        }
                    }
                    if let Some(tags) = &stream.tags {
                        probe.video_tags.clone_from(tags);
                    }
                    if probe.duration_s.is_none() {
                        probe.duration_s = parse_opt_f64(stream.duration.as_deref());
                    }
                }
            }
            Some("audio") => {
                probe.audio_stream_indices.push(stream_index);
                probe
                    .audio_codecs
                    .push(stream.codec_name.clone().unwrap_or_default());
                probe.audio_channels.push(stream.channels.unwrap_or(0));
                probe
                    .audio_layouts
                    .push(stream.channel_layout.clone().unwrap_or_default());
            }
            Some("subtitle") => {
                probe.subtitle_stream_indices.push(stream_index);
                probe
                    .subtitle_codecs
                    .push(stream.codec_name.clone().unwrap_or_default());
            }
            _ => {}
        }
    }
    if probe.video_streams == 0 {
        return Err(VideoError::Verification(format!(
            "в {} не найден видеопоток",
            path.display()
        )));
    }
    Ok(probe)
}

fn check_color(input: Option<&str>, output: Option<&str>, label: &str) -> Result<(), VideoError> {
    let Some(input_value) = input else {
        return Ok(());
    };
    let known = !matches!(input_value, "unknown" | "reserved" | "unspecified" | "");
    if known && input_value != output.unwrap_or_default() {
        return Err(VideoError::Verification(format!(
            "цветовой тег {label} не сохранён: было «{input_value}», стало {output:?}"
        )));
    }
    Ok(())
}

/// Чистая проверка сводок входа/выхода по настройкам (unit-тестируемая).
#[cfg(test)]
fn check_probes(
    input: &VideoProbe,
    output: &VideoProbe,
    settings: &VideoSettings,
) -> Result<(), VideoError> {
    check_probes_with_plan(input, output, settings, None)
}

fn check_probes_with_plan(
    input: &VideoProbe,
    output: &VideoProbe,
    settings: &VideoSettings,
    plan: Option<&FeaturePlan>,
) -> Result<(), VideoError> {
    if output.video_streams != 1 {
        return Err(VideoError::Verification(format!(
            "ожидался 1 видеопоток, получено {}",
            output.video_streams
        )));
    }
    if output.video_codec.as_deref() != Some("av1") {
        return Err(VideoError::Verification(format!(
            "ожидался кодек av1, получен {:?}",
            output.video_codec
        )));
    }
    let expected_pix_fmt = wanted_pix_fmt(settings.bit_depth);
    if output.pix_fmt.as_deref() != Some(expected_pix_fmt) {
        return Err(VideoError::Verification(format!(
            "ожидался pix_fmt {expected_pix_fmt}, получен {:?}",
            output.pix_fmt
        )));
    }
    if output.frame_count == 0 {
        return Err(VideoError::Verification(
            "в результате 0 кадров (ffprobe)".to_owned(),
        ));
    }
    let out_dur = output.duration_s.unwrap_or(0.0);
    if out_dur <= 0.0 {
        return Err(VideoError::Verification(
            "ffprobe не определил длительность результата".to_owned(),
        ));
    }
    if let Some(in_dur) = input.duration_s
        && in_dur > 0.0
    {
        let tolerance = (in_dur * 0.05).max(0.5);
        if (out_dur - in_dur).abs() > tolerance {
            return Err(VideoError::Verification(format!(
                "длительность результата {out_dur:.2} с отличается от входа {in_dur:.2} с"
            )));
        }
    }
    // Разрешение: без ресайза — совпадает со входом; с ресайзом — в пределах цели.
    match (settings.resize.width, settings.resize.height) {
        (None, None) => {
            if let (Some(iw), Some(ih), Some(ow), Some(oh)) =
                (input.width, input.height, output.width, output.height)
                && (iw != ow || ih != oh)
            {
                return Err(VideoError::Verification(format!(
                    "разрешение изменилось без ресайза: было {iw}x{ih}, стало {ow}x{oh}"
                )));
            }
        }
        (Some(w), None) => {
            if output.width != Some(w) {
                return Err(VideoError::Verification(format!(
                    "ожидалась ширина {w}, получено {:?}",
                    output.width
                )));
            }
        }
        (None, Some(h)) => {
            if output.height != Some(h) {
                return Err(VideoError::Verification(format!(
                    "ожидалась высота {h}, получено {:?}",
                    output.height
                )));
            }
        }
        (Some(w), Some(h)) => {
            let ow = output.width.unwrap_or(0);
            let oh = output.height.unwrap_or(0);
            if ow == 0 || oh == 0 || ow > w || oh > h {
                return Err(VideoError::Verification(format!(
                    "результат {ow}x{oh} не вписывается в цель {w}x{h}"
                )));
            }
        }
    }
    // Аудио: число дорожек соответствует политике MultiAudioTracks (все или первая),
    // кодек — выбранной политике copy/Opus/AAC.
    let multi_removed = plan.is_some_and(|p| {
        outcome_of(p, FeatureId::MultiAudioTracks) == shrink_core::FeatureOutcome::Removed
    });
    let expected_audio = if multi_removed {
        usize::from(!input.audio_codecs.is_empty())
    } else {
        input.audio_codecs.len()
    };
    if output.audio_codecs.len() != expected_audio {
        return Err(VideoError::Verification(format!(
            "число аудиодорожек не соответствует ожиданию: было {}, ожидалось {expected_audio}, стало {}",
            input.audio_codecs.len(),
            output.audio_codecs.len()
        )));
    }
    match settings.audio.codec {
        AudioCodec::Copy => {
            let expected_codecs: Vec<String> = input
                .audio_codecs
                .iter()
                .take(expected_audio)
                .cloned()
                .collect();
            if expected_codecs != output.audio_codecs {
                return Err(VideoError::Verification(format!(
                    "аудио copy не сохранено: было {expected_codecs:?}, стало {:?}",
                    output.audio_codecs
                )));
            }
        }
        AudioCodec::Opus => {
            if output.audio_codecs.iter().any(|c| c != "opus") {
                return Err(VideoError::Verification(format!(
                    "ожидался аудиокодек opus, получено {:?}",
                    output.audio_codecs
                )));
            }
        }
        AudioCodec::Aac => {
            if output.audio_codecs.iter().any(|c| c != "aac") {
                return Err(VideoError::Verification(format!(
                    "ожидался аудиокодек aac, получено {:?}",
                    output.audio_codecs
                )));
            }
        }
    }
    if matches!(settings.container, Container::Mkv | Container::Mp4) {
        let subtitles_removed = plan.is_some_and(|p| {
            outcome_of(p, FeatureId::Subtitles) == shrink_core::FeatureOutcome::Removed
        });
        let expected_subtitles = if subtitles_removed {
            0
        } else {
            input.subtitle_codecs.len()
        };
        if expected_subtitles != output.subtitle_codecs.len() {
            return Err(VideoError::Verification(format!(
                "число субтитров не соответствует ожиданию: было {}, ожидалось {expected_subtitles}, стало {}",
                input.subtitle_codecs.len(),
                output.subtitle_codecs.len()
            )));
        }
        let chapters_removed = plan.is_some_and(|p| {
            outcome_of(p, FeatureId::Chapters) == shrink_core::FeatureOutcome::Removed
        });
        let expected_chapters = if chapters_removed { 0 } else { input.chapters };
        if expected_chapters != output.chapters {
            return Err(VideoError::Verification(format!(
                "число глав не соответствует ожиданию: было {}, ожидалось {expected_chapters}, стало {}",
                input.chapters, output.chapters
            )));
        }
    }
    let cover_removed = plan.is_some_and(|p| {
        outcome_of(p, FeatureId::CoverArt) == shrink_core::FeatureOutcome::Removed
    });
    let expected_covers = if cover_removed {
        0
    } else {
        input.cover_stream_indices.len()
    };
    if output.cover_stream_indices.len() != expected_covers {
        return Err(VideoError::Verification(format!(
            "число обложек не соответствует ожиданию: было {}, ожидалось {expected_covers}, стало {}",
            input.cover_stream_indices.len(),
            output.cover_stream_indices.len()
        )));
    }
    check_color(
        input.color_range.as_deref(),
        output.color_range.as_deref(),
        "color_range",
    )?;
    check_color(
        input.color_space.as_deref(),
        output.color_space.as_deref(),
        "color_space",
    )?;
    check_color(
        input.color_transfer.as_deref(),
        output.color_transfer.as_deref(),
        "color_transfer",
    )?;
    check_color(
        input.color_primaries.as_deref(),
        output.color_primaries.as_deref(),
        "color_primaries",
    )?;
    if !container_matches(settings.container, output.format_name.as_deref()) {
        return Err(VideoError::Verification(format!(
            "контейнер результата {:?} не соответствует {:?}",
            output.format_name, settings.container
        )));
    }
    Ok(())
}

/// Проверяет результат через ffprobe: кодеки, кадры, длительность, аудио,
/// субтитры/главы, цветовые теги и контейнер.
pub fn verify_video_output_with_ffprobe(
    ffprobe: &Path,
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
) -> Result<VideoProbe, VideoError> {
    let input_probe = probe_video(ffprobe, input)?;
    let output_probe = probe_video(ffprobe, output)?;
    let plan = plan_video(&input_probe, settings)?;
    check_probes_with_plan(&input_probe, &output_probe, settings, Some(&plan))?;
    let output_features = detect_video_features(&output_probe);
    verify_plan_output(&plan, &output_features)?;
    Ok(output_probe)
}

/// Проверяет результат, находя ffprobe рядом с ffmpeg.
pub fn verify_video_output(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    settings: &VideoSettings,
) -> Result<VideoProbe, VideoError> {
    let ffprobe = resolve_ffprobe(ffmpeg);
    verify_video_output_with_ffprobe(&ffprobe, input, output, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::model::{AudioSettings, Resize, VideoEncoder, VideoRate};

    fn settings() -> VideoSettings {
        VideoSettings {
            encoder: VideoEncoder::SvtAv1,
            container: Container::Mp4,
            rate: VideoRate::Crf { crf: 30 },
            bit_depth: BitDepth::Eight,
            audio: AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        }
    }

    fn base_probes() -> (VideoProbe, VideoProbe) {
        let input = VideoProbe {
            format_name: Some("mov,mp4,m4a,3gp,3g2,mj2".to_owned()),
            duration_s: Some(2.0),
            video_streams: 1,
            video_codec: Some("h264".to_owned()),
            width: Some(320),
            height: Some(240),
            pix_fmt: Some("yuv420p".to_owned()),
            frame_count: 48,
            color_range: Some("tv".to_owned()),
            color_space: Some("bt709".to_owned()),
            color_transfer: Some("bt709".to_owned()),
            color_primaries: Some("bt709".to_owned()),
            audio_codecs: vec!["aac".to_owned()],
            audio_stream_indices: vec![1],
            subtitle_codecs: Vec::new(),
            chapters: 0,
            ..VideoProbe::default()
        };
        let mut output = input.clone();
        output.video_codec = Some("av1".to_owned());
        (input, output)
    }

    #[test]
    fn valid_av1_output_passes() {
        let (input, output) = base_probes();
        assert!(check_probes(&input, &output, &settings()).is_ok());
    }

    #[test]
    fn rejects_wrong_codec_pix_fmt_resolution_and_duration() {
        let (input, mut output) = base_probes();
        let s = settings();
        output.video_codec = Some("h264".to_owned());
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        let ten = VideoSettings {
            bit_depth: BitDepth::Ten,
            ..s.clone()
        };
        assert!(matches!(
            check_probes(&input, &output, &ten),
            Err(VideoError::Verification(_))
        ));
        output.pix_fmt = Some("yuv420p10le".to_owned());
        assert!(check_probes(&input, &output, &ten).is_ok());

        let (input, mut output) = base_probes();
        output.width = Some(640);
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        output.duration_s = Some(9.0);
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));
    }

    #[test]
    fn rejects_audio_frames_chapters_color_and_container_mismatch() {
        let s = settings();
        let (input, mut output) = base_probes();
        output.frame_count = 0;
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        output.audio_codecs.clear();
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        output.chapters = 1;
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        output.color_space = Some("bt2020nc".to_owned());
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));

        let (input, mut output) = base_probes();
        output.format_name = Some("matroska,webm".to_owned());
        assert!(matches!(
            check_probes(&input, &output, &s),
            Err(VideoError::Verification(_))
        ));
    }

    #[test]
    fn resize_checks_bound_and_audio_reencode_policies() {
        let (input, output) = base_probes();
        let resized = VideoSettings {
            resize: Resize {
                width: Some(160),
                height: Some(120),
            },
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 64,
            },
            ..settings()
        };
        assert!(check_probes(&input, &output, &resized).is_err());
        let mut small = output.clone();
        small.width = Some(160);
        small.height = Some(120);
        small.audio_codecs = vec!["opus".to_owned()];
        assert!(check_probes(&input, &small, &resized).is_ok());
        small.audio_codecs = vec!["aac".to_owned()];
        assert!(check_probes(&input, &small, &resized).is_err());
    }
}
