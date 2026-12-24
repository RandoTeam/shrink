//! Host-интеграционные тесты видео-конвейера (запускаются с `--ignored`).

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, Instant};

    use shrink_core::model::{
        AudioCodec, AudioSettings, BitDepth, Container, Resize, VideoEncoder, VideoRate,
        VideoSettings,
    };
    use shrink_core::presets::{VideoPresetId, video_preset};
    use shrink_core::{FeatureId, FeaturePolicy};
    use shrink_pipeline::soc::SocProfile;

    use crate::features::{detect_video_features, plan_video};
    use crate::verify::{VideoProbe, probe_video, verify_video_output};
    use crate::{
        FfmpegProgress, VideoError, VideoRunOptions, convert_video, finish_video, spawn_video,
    };

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .unwrap()
    }

    fn host_ffmpeg() -> PathBuf {
        if let Ok(p) = std::env::var("SHRINK_FFMPEG") {
            return PathBuf::from(p);
        }
        let p = workspace_root().join("native/host/bin/ffmpeg");
        if p.exists() {
            p
        } else {
            PathBuf::from("ffmpeg")
        }
    }

    fn host_ffprobe() -> PathBuf {
        if let Ok(p) = std::env::var("SHRINK_FFPROBE") {
            return PathBuf::from(p);
        }
        let p = workspace_root().join("native/host/bin/ffprobe");
        if p.exists() {
            p
        } else {
            PathBuf::from("ffprobe")
        }
    }

    fn make_clip(dir: &Path, name: &str, seconds: u32, size: &str) -> PathBuf {
        let out = dir.join(name);
        let status = Command::new(host_ffmpeg())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc2=size={size}:rate=24"),
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-t",
                &seconds.to_string(),
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
                out.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "не удалось создать видео-фикстуру {name}");
        out
    }

    fn probe(path: &Path, entries: &str, stream: &str) -> String {
        let out = Command::new(host_ffprobe())
            .args([
                "-v",
                "error",
                "-select_streams",
                stream,
                "-show_entries",
                entries,
                "-of",
                "default=nw=1",
            ])
            .arg(path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "ffprobe: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1/libaom (host)"]
    fn film_archive_av1_ten_bit_preserves_resolution_and_audio() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 2, "320x240");
        let output = dir.path().join("out.mp4");
        let settings = video_preset(VideoPresetId::FilmArchive);
        let opts = VideoRunOptions {
            threads: 2,
            soc_profile: SocProfile::Generic,
            input_width: 320,
            input_height: 240,
        };
        let result = convert_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        assert!(result.bytes > 0);
        let video = probe(&output, "stream=codec_name,width,height,pix_fmt", "v:0");
        assert!(video.contains("codec_name=av1"), "{video}");
        assert!(video.contains("width=320"), "{video}");
        assert!(video.contains("height=240"), "{video}");
        assert!(video.contains("pix_fmt=yuv420p10le"), "{video}");
        let audio = probe(&output, "stream=codec_name", "a:0");
        assert!(
            audio.contains("codec_name=aac"),
            "аудио copy ожидалось: {audio}"
        );
    }

    #[test]
    #[ignore = "требует ffmpeg с libaom/libopus (host)"]
    fn libaom_target_bitrate_mkv_opus() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 2, "320x240");
        let output = dir.path().join("out.mkv");
        let settings = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            container: Container::Mkv,
            rate: VideoRate::TargetBitrate { kbps: 250 },
            preset: 6,
            bit_depth: shrink_core::BitDepth::Ten,
            denoise: 1,
            deband: true,
            sharpen: 1,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 64,
            },
            ..VideoSettings::default()
        };
        let opts = VideoRunOptions {
            threads: 2,
            soc_profile: SocProfile::Generic,
            input_width: 320,
            input_height: 240,
        };
        let result = convert_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        assert!(result.bytes > 0);
        let video = probe(&output, "stream=codec_name,width,height", "v:0");
        assert!(video.contains("codec_name=av1"), "{video}");
        let audio = probe(&output, "stream=codec_name", "a:0");
        assert!(audio.contains("codec_name=opus"), "{audio}");
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host); реальная пауза/продолжение"]
    fn pause_resume_continues_same_process_without_restart() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 8, "640x360");
        let output = dir.path().join("out.mkv");
        let settings = VideoSettings {
            container: Container::Mkv,
            rate: VideoRate::Crf { crf: 34 },
            preset: 7,
            bit_depth: shrink_core::BitDepth::Eight,
            denoise: 0,
            sharpen: 0,
            deband: false,
            film_grain: 0,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 64,
            },
            ..VideoSettings::default()
        };
        let opts = VideoRunOptions {
            threads: 1,
            soc_profile: SocProfile::Generic,
            input_width: 640,
            input_height: 360,
        };
        let mut process = spawn_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        let pid_before = process.pid();
        let deadline = Instant::now() + Duration::from_secs(40);
        let mut progress = FfmpegProgress::default();
        let mut reached = false;
        while Instant::now() < deadline && !reached {
            let line = process
                .stdout()
                .recv_timeout(Duration::from_millis(500))
                .unwrap_or_default();
            if !line.is_empty() {
                progress.apply_line(&line);
                if progress.out_time_us.unwrap_or(0) >= 1_000_000 {
                    reached = true;
                }
            }
            // Если процесс уже завершился, тест не имеет смысла.
            if progress.finished {
                break;
            }
        }
        assert!(
            reached,
            "не дождались прогресса >= 1 c (progress={progress:?})"
        );
        process.pause().unwrap();
        assert!(
            process.wait_until_stopped(Duration::from_secs(3)),
            "процесс не перешёл в T"
        );
        assert!(process.is_stopped_in_proc());
        let paused_progress = progress.out_time_us;
        let size_before = std::fs::metadata(&output).map_or(0, |m| m.len());
        std::thread::sleep(Duration::from_millis(1200));
        let size_after = std::fs::metadata(&output).map_or(0, |m| m.len());
        assert_eq!(
            size_before, size_after,
            "staging-файл не должен расти на паузе"
        );
        assert!(
            process.is_stopped_in_proc(),
            "процесс должен оставаться в T"
        );
        // За время паузы новых строк прогресса быть не должно (канал может содержать буферизованные до паузы, но время не растёт).
        process.resume().unwrap();
        assert_eq!(process.pid(), pid_before, "тот же процесс PID");
        let result =
            finish_video(&mut process, &output, settings.container, settings.encoder).unwrap();
        assert!(result.bytes > 0);
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
        let video = probe(&output, "stream=codec_name,duration", "v:0");
        assert!(video.contains("codec_name=av1"), "{video}");
        assert!(paused_progress.is_some());
        // Выход должен быть валидным и непустым.
        assert!(std::fs::metadata(&output).unwrap().len() > 1000);
    }

    fn make_media_clip(
        dir: &Path,
        name: &str,
        video_lavfi: &str,
        audio_lavfi: Option<&str>,
        seconds: u32,
        x264_extra: &[&str],
    ) -> PathBuf {
        let out = dir.join(name);
        let mut cmd = Command::new(host_ffmpeg());
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            video_lavfi,
        ]);
        if let Some(audio) = audio_lavfi {
            cmd.args(["-f", "lavfi", "-i", audio]);
        }
        cmd.args([
            "-t",
            &seconds.to_string(),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ]);
        cmd.args(x264_extra);
        if audio_lavfi.is_some() {
            cmd.args(["-c:a", "aac", "-shortest"]);
        }
        cmd.arg(&out);
        let status = cmd.status().unwrap();
        assert!(status.success(), "не удалось создать видео-фикстуру {name}");
        out
    }

    fn make_multi_track_mkv(dir: &Path) -> PathBuf {
        let srt = dir.join("subs.srt");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,500\nHello Shrink\n").unwrap();
        let meta = dir.join("meta.txt");
        std::fs::write(
            &meta,
            ";FFMETADATA1\ntitle=Shrink Test\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\ntitle=Chapter One\n",
        )
        .unwrap();
        let out = dir.join("multi.mkv");
        let status = Command::new(host_ffmpeg())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=880",
                "-i",
                srt.to_str().unwrap(),
                "-f",
                "ffmetadata",
                "-i",
                meta.to_str().unwrap(),
                "-t",
                "2",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-map",
                "2:a",
                "-map",
                "3:s",
                "-map_metadata",
                "4",
                "-map_chapters",
                "4",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-c:s",
                "copy",
            ])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success(), "не удалось создать multi-track MKV");
        out
    }

    fn probe_path(path: &Path) -> VideoProbe {
        probe_video(&host_ffprobe(), path).unwrap()
    }

    fn svt_fast(bit_depth: BitDepth, container: Container, audio: AudioSettings) -> VideoSettings {
        VideoSettings {
            encoder: VideoEncoder::SvtAv1,
            container,
            rate: VideoRate::Crf { crf: 34 },
            preset: 9,
            bit_depth,
            audio,
            ..VideoSettings::default()
        }
    }

    fn options_320x240() -> VideoRunOptions {
        VideoRunOptions {
            threads: 2,
            soc_profile: SocProfile::Generic,
            input_width: 320,
            input_height: 240,
        }
    }

    fn mp4_box(tag: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = u32::try_from(8 + payload.len()).unwrap();
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&tag);
        out.extend_from_slice(payload);
        out
    }

    struct Mp4Box<'a> {
        tag: &'a [u8],
        raw: &'a [u8],
        payload: &'a [u8],
    }

    fn split_mp4_boxes(buf: &[u8]) -> Option<Vec<Mp4Box<'_>>> {
        let mut out = Vec::new();
        let mut i = 0usize;
        while i + 8 <= buf.len() {
            let size = u32::from_be_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]) as usize;
            if size < 8 || i + size > buf.len() {
                return None;
            }
            let raw = &buf[i..i + size];
            out.push(Mp4Box {
                tag: &raw[4..8],
                raw,
                payload: &raw[8..],
            });
            i += size;
        }
        if i == buf.len() { Some(out) } else { None }
    }

    fn svhd_box() -> Vec<u8> {
        mp4_box(*b"svhd", &[0, 0, 0, 0, b'L', b'a', b'v', b'f', 0])
    }

    fn sv3d_box() -> Vec<u8> {
        let svhd = svhd_box();
        let prhd = mp4_box(*b"prhd", &[0u8; 16]);
        let equi = mp4_box(*b"equi", &[0u8; 20]);
        let mut proj_payload = Vec::new();
        proj_payload.extend_from_slice(&prhd);
        proj_payload.extend_from_slice(&equi);
        let proj = mp4_box(*b"proj", &proj_payload);
        let mut payload = Vec::new();
        payload.extend_from_slice(&svhd);
        payload.extend_from_slice(&proj);
        mp4_box(*b"sv3d", &payload)
    }

    fn inject_sv3d_into_stsd(payload: &[u8]) -> Option<Vec<u8>> {
        if payload.len() < 8 {
            return None;
        }
        let rest = &payload[8..];
        let entries = split_mp4_boxes(rest)?;
        let mut changed = false;
        let mut new_entries = Vec::new();
        for entry in entries {
            if !changed
                && matches!(
                    entry.tag,
                    b"avc1" | b"av01" | b"hev1" | b"hvc1" | b"vp09" | b"mp4v"
                )
            {
                let mut entry_payload = entry.payload.to_vec();
                entry_payload.extend_from_slice(&sv3d_box());
                let tag: [u8; 4] = entry.tag.try_into().ok()?;
                new_entries.extend_from_slice(&mp4_box(tag, &entry_payload));
                changed = true;
            } else {
                new_entries.extend_from_slice(entry.raw);
            }
        }
        if !changed {
            return None;
        }
        let mut out = Vec::with_capacity(payload.len() + 85);
        out.extend_from_slice(&payload[..8]);
        out.extend_from_slice(&new_entries);
        Some(out)
    }

    fn inject_sv3d_node(raw: &[u8]) -> Option<Vec<u8>> {
        if raw.len() < 8 {
            return None;
        }
        let tag = &raw[4..8];
        let payload = &raw[8..];
        if tag == b"stsd" {
            return inject_sv3d_into_stsd(payload).map(|p| mp4_box(*b"stsd", &p));
        }
        if matches!(tag, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl") {
            let children = split_mp4_boxes(payload)?;
            let mut changed = false;
            let mut new_payload = Vec::new();
            for child in children {
                if let Some(updated) = inject_sv3d_node(child.raw) {
                    new_payload.extend_from_slice(&updated);
                    changed = true;
                } else {
                    new_payload.extend_from_slice(child.raw);
                }
            }
            if changed {
                let tag: [u8; 4] = tag.try_into().ok()?;
                return Some(mp4_box(tag, &new_payload));
            }
        }
        None
    }

    fn make_spherical_mp4(dir: &Path, name: &str) -> PathBuf {
        let base = make_media_clip(
            dir,
            name,
            "testsrc2=size=320x240:rate=24",
            Some("sine=frequency=440"),
            2,
            &[],
        );
        let bytes = std::fs::read(&base).unwrap();
        let top = split_mp4_boxes(&bytes).expect("mp4 должен состоять из боксов");
        let mut out = Vec::new();
        let mut changed = false;
        for b in top {
            if let Some(updated) = inject_sv3d_node(b.raw) {
                out.extend_from_slice(&updated);
                changed = true;
            } else {
                out.extend_from_slice(b.raw);
            }
        }
        assert!(changed, "не найден stsd видеодорожки для sv3d");
        std::fs::write(&base, out).unwrap();
        base
    }

    fn make_hdr10_clip(dir: &Path) -> PathBuf {
        make_media_clip(
            dir,
            "hdr10.mp4",
            "testsrc2=size=320x240:rate=24",
            Some("sine=frequency=440"),
            2,
            &[
                "-pix_fmt",
                "yuv420p10le",
                "-x264-params",
                "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
                "-color_range",
                "tv",
                "-color_primaries",
                "bt2020",
                "-color_trc",
                "smpte2084",
                "-colorspace",
                "bt2020nc",
            ],
        )
    }

    fn make_spatial_audio_clip(dir: &Path) -> PathBuf {
        make_media_clip(
            dir,
            "spatial.mp4",
            "testsrc2=size=320x240:rate=24",
            Some("sine=frequency=440"),
            2,
            &["-ac", "6"],
        )
    }

    fn make_cover_mp4(dir: &Path) -> PathBuf {
        let cover = dir.join("cover.jpg");
        let status = Command::new(host_ffmpeg())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=red:s=64x48",
                "-frames:v",
                "1",
                cover.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        let out = dir.join("with-cover.mp4");
        let status = Command::new(host_ffmpeg())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-i",
                cover.to_str().unwrap(),
                "-t",
                "2",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-map",
                "2:v",
                "-c:v:0",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-c:v:1",
                "mjpeg",
                "-disposition:v:1",
                "attached_pic",
                "-f",
                "mp4",
            ])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success(), "не удалось создать MP4 с обложкой");
        out
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1/libaom/libopus (host; шаг 15: video matrix)"]
    fn matrix_sharp_fixture_svtav1_8bit_mp4_copy_audio() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_media_clip(
            dir.path(),
            "sharp.mp4",
            "testsrc2=size=320x240:rate=24",
            Some("sine=frequency=440"),
            2,
            &[],
        );
        let output = dir.path().join("sharp-av1.mp4");
        let settings = svt_fast(
            BitDepth::Eight,
            Container::Mp4,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        let result = convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        assert_eq!(result.container, Container::Mp4);
        assert_eq!(result.encoder, VideoEncoder::SvtAv1);
        assert!(result.bytes > 0);
        let probe = probe_path(&output);
        assert_eq!(probe.video_codec.as_deref(), Some("av1"));
        assert_eq!((probe.width, probe.height), (Some(320), Some(240)));
        assert_eq!(probe.pix_fmt.as_deref(), Some("yuv420p"));
        assert!(probe.frame_count > 0);
        assert_eq!(probe.audio_codecs, vec!["aac".to_owned()]);
        assert!(
            probe
                .format_name
                .as_deref()
                .unwrap_or_default()
                .contains("mp4")
        );
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1/libopus (host; шаг 15: video matrix)"]
    fn matrix_grain_fixture_svtav1_10bit_film_grain_mkv_opus() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_media_clip(
            dir.path(),
            "grain.mp4",
            "testsrc2=size=320x240:rate=24,noise=alls=18:allf=t+u",
            Some("sine=frequency=440"),
            2,
            &[],
        );
        let output = dir.path().join("grain-av1.mkv");
        let settings = VideoSettings {
            film_grain: 10,
            film_grain_denoise: false,
            denoise: 1,
            deband: true,
            sharpen: 1,
            ..svt_fast(
                BitDepth::Ten,
                Container::Mkv,
                AudioSettings {
                    codec: AudioCodec::Opus,
                    bitrate_kbps: 64,
                },
            )
        };
        let result = convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        assert_eq!(result.container, Container::Mkv);
        let probe = probe_path(&output);
        assert_eq!(probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(probe.pix_fmt.as_deref(), Some("yuv420p10le"));
        assert_eq!(probe.audio_codecs, vec!["opus".to_owned()]);
        assert!(
            probe
                .format_name
                .as_deref()
                .unwrap_or_default()
                .contains("matroska")
        );
        assert!(probe.frame_count > 0);
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 15: video matrix)"]
    fn matrix_animation_fixture_low_fps_aac_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_media_clip(
            dir.path(),
            "animation.mp4",
            "testsrc2=size=320x240:rate=8",
            Some("sine=frequency=330"),
            2,
            &[],
        );
        let output = dir.path().join("animation-av1.mp4");
        let settings = VideoSettings {
            rate: VideoRate::Crf { crf: 32 },
            ..svt_fast(
                BitDepth::Eight,
                Container::Mp4,
                AudioSettings {
                    codec: AudioCodec::Aac,
                    bitrate_kbps: 64,
                },
            )
        };
        convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        let probe = probe_path(&output);
        assert_eq!(probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(probe.pix_fmt.as_deref(), Some("yuv420p"));
        assert_eq!(probe.audio_codecs, vec!["aac".to_owned()]);
        assert!(probe.frame_count > 0);
        assert!((probe.duration_s.unwrap_or(0.0) - 2.0).abs() <= 0.5);
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libaom/libopus (host; шаг 15: video matrix)"]
    fn matrix_dark_fixture_libaom_webm_opus_target_bitrate() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_media_clip(
            dir.path(),
            "dark.mp4",
            "testsrc2=size=320x240:rate=24,eq=brightness=-0.35:contrast=0.7",
            Some("sine=frequency=220"),
            2,
            &[],
        );
        let output = dir.path().join("dark-av1.webm");
        let settings = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            container: Container::Webm,
            rate: VideoRate::TargetBitrate { kbps: 150 },
            preset: 8,
            bit_depth: BitDepth::Eight,
            deband: true,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 48,
            },
            ..VideoSettings::default()
        };
        let result = convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        assert_eq!(result.encoder, VideoEncoder::AomAv1);
        assert_eq!(result.container, Container::Webm);
        let probe = probe_path(&output);
        assert_eq!(probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(probe.pix_fmt.as_deref(), Some("yuv420p"));
        assert_eq!(probe.audio_codecs, vec!["opus".to_owned()]);
        assert!(
            probe
                .format_name
                .as_deref()
                .unwrap_or_default()
                .contains("webm")
        );
        assert!(probe.frame_count > 0);
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 15: video matrix)"]
    fn matrix_resize_and_color_tags_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_media_clip(
            dir.path(),
            "color-tags.mp4",
            "testsrc2=size=320x240:rate=24",
            Some("sine=frequency=440"),
            2,
            &[
                "-x264-params",
                "colorprim=bt709:transfer=bt709:colormatrix=bt709",
                "-color_range",
                "tv",
            ],
        );
        let input_probe = probe_path(&input);
        assert_eq!(input_probe.color_space.as_deref(), Some("bt709"));
        assert_eq!(input_probe.color_primaries.as_deref(), Some("bt709"));
        assert_eq!(input_probe.color_transfer.as_deref(), Some("bt709"));
        assert_eq!(input_probe.color_range.as_deref(), Some("tv"));

        let output = dir.path().join("resized-av1.mp4");
        let settings = VideoSettings {
            resize: Resize {
                width: Some(160),
                height: Some(120),
            },
            ..svt_fast(
                BitDepth::Eight,
                Container::Mp4,
                AudioSettings {
                    codec: AudioCodec::Copy,
                    bitrate_kbps: 128,
                },
            )
        };
        convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        let probe = probe_path(&output);
        assert_eq!(probe.video_codec.as_deref(), Some("av1"));
        assert_eq!((probe.width, probe.height), (Some(160), Some(120)));
        assert_eq!(probe.color_space.as_deref(), Some("bt709"));
        assert_eq!(probe.color_primaries.as_deref(), Some("bt709"));
        assert_eq!(probe.color_transfer.as_deref(), Some("bt709"));
        assert_eq!(probe.color_range.as_deref(), Some("tv"));
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 15: video matrix)"]
    fn matrix_multi_audio_subtitles_chapters_mkv_and_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_multi_track_mkv(dir.path());
        let input_probe = probe_path(&input);
        assert_eq!(input_probe.audio_codecs.len(), 2);
        assert_eq!(input_probe.subtitle_codecs.len(), 1);
        assert_eq!(input_probe.chapters, 1);

        let mkv_out = dir.path().join("multi-av1.mkv");
        let mkv_settings = svt_fast(
            BitDepth::Eight,
            Container::Mkv,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        convert_video(
            &host_ffmpeg(),
            &input,
            &mkv_out,
            &mkv_settings,
            &options_320x240(),
        )
        .unwrap();
        let mkv_probe = probe_path(&mkv_out);
        assert_eq!(mkv_probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(mkv_probe.audio_codecs.len(), 2);
        assert_eq!(mkv_probe.subtitle_codecs, vec!["subrip".to_owned()]);
        assert_eq!(mkv_probe.chapters, 1);
        verify_video_output(&host_ffmpeg(), &input, &mkv_out, &mkv_settings).unwrap();

        let mp4_out = dir.path().join("multi-av1.mp4");
        let mp4_settings = svt_fast(
            BitDepth::Eight,
            Container::Mp4,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        convert_video(
            &host_ffmpeg(),
            &input,
            &mp4_out,
            &mp4_settings,
            &options_320x240(),
        )
        .unwrap();
        let mp4_probe = probe_path(&mp4_out);
        assert_eq!(mp4_probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(mp4_probe.audio_codecs.len(), 2);
        assert_eq!(mp4_probe.subtitle_codecs, vec!["mov_text".to_owned()]);
        assert_eq!(mp4_probe.chapters, 1);
        verify_video_output(&host_ffmpeg(), &input, &mp4_out, &mp4_settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 16: feature_preservation)"]
    fn feature_preservation_hdr10_video() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_hdr10_clip(dir.path());
        let in_probe = probe_path(&input);
        assert_eq!(in_probe.color_transfer.as_deref(), Some("smpte2084"));
        assert_eq!(in_probe.color_primaries.as_deref(), Some("bt2020"));
        let features = detect_video_features(&in_probe);
        assert!(
            features.contains(&FeatureId::Hdr10),
            "HDR10 не распознан: {features:?}"
        );

        let output = dir.path().join("hdr10-out.mp4");
        let settings = VideoSettings {
            rate: VideoRate::Crf { crf: 36 },
            ..svt_fast(
                BitDepth::Ten,
                Container::Mp4,
                AudioSettings {
                    codec: AudioCodec::Copy,
                    bitrate_kbps: 128,
                },
            )
        };
        convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        let out_probe = probe_path(&output);
        assert_eq!(out_probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(out_probe.pix_fmt.as_deref(), Some("yuv420p10le"));
        assert_eq!(out_probe.color_transfer.as_deref(), Some("smpte2084"));
        assert_eq!(out_probe.color_primaries.as_deref(), Some("bt2020"));
        assert_eq!(out_probe.color_space.as_deref(), Some("bt2020nc"));
        assert!(detect_video_features(&out_probe).contains(&FeatureId::Hdr10));
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();

        // 8-бит + Preserve HDR10 → блокировка планом; 8-бит + Remove → честный Unsupported
        // (HDR→SDR tone-mapping в сборке не реализован).
        let eight_settings = VideoSettings {
            bit_depth: BitDepth::Eight,
            ..settings.clone()
        };
        let blocked_out = dir.path().join("hdr10-8bit.mp4");
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &blocked_out,
            &eight_settings,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::FeatureBlocked(_)), "{err:?}");
        assert!(!blocked_out.exists());

        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::Hdr10, FeaturePolicy::Remove);
        let remove_settings = VideoSettings {
            feature_policies: policies,
            ..eight_settings
        };
        let remove_out = dir.path().join("hdr10-remove.mp4");
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &remove_out,
            &remove_settings,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::Unsupported(_)), "{err:?}");
        assert!(!remove_out.exists());
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 16: feature_preservation)"]
    fn feature_preservation_spherical_360_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_spherical_mp4(dir.path(), "spherical-in.mp4");
        let in_probe = probe_path(&input);
        assert_eq!(
            in_probe.spherical_projection.as_deref(),
            Some("equirectangular"),
            "sv3d должен читаться ffprobe: {in_probe:?}"
        );
        let features = detect_video_features(&in_probe);
        assert!(
            features.contains(&FeatureId::Spherical360),
            "360 не распознан: {features:?}"
        );

        let settings = svt_fast(
            BitDepth::Eight,
            Container::Mp4,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        let output = dir.path().join("spherical-out.mp4");
        convert_video(
            &host_ffmpeg(),
            &input,
            &output,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        let out_probe = probe_path(&output);
        assert_eq!(
            out_probe.spherical_projection.as_deref(),
            Some("equirectangular")
        );
        assert!(detect_video_features(&out_probe).contains(&FeatureId::Spherical360));
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();

        // Remove в MP4 (без -strict unofficial movenc не пишет sv3d).
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::Spherical360, FeaturePolicy::Remove);
        let removed_settings = VideoSettings {
            feature_policies: policies.clone(),
            ..settings.clone()
        };
        let removed_out = dir.path().join("spherical-removed.mp4");
        convert_video(
            &host_ffmpeg(),
            &input,
            &removed_out,
            &removed_settings,
            &options_320x240(),
        )
        .unwrap();
        let removed_probe = probe_path(&removed_out);
        assert!(removed_probe.spherical_projection.is_none());
        assert!(!detect_video_features(&removed_probe).contains(&FeatureId::Spherical360));
        verify_video_output(&host_ffmpeg(), &input, &removed_out, &removed_settings).unwrap();

        // Remove в MKV → типизированный Unsupported (muxer сохраняет projection).
        let mkv_settings = VideoSettings {
            container: Container::Mkv,
            feature_policies: policies,
            ..settings
        };
        let mkv_out = dir.path().join("spherical-removed.mkv");
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &mkv_out,
            &mkv_settings,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::Unsupported(_)), "{err:?}");
        assert!(!mkv_out.exists());
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 16: feature_preservation)"]
    fn feature_preservation_spatial_audio_preserve_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_spatial_audio_clip(dir.path());
        let in_probe = probe_path(&input);
        assert!(
            in_probe.audio_channels.iter().any(|c| *c > 2),
            "ожидался многоканальный звук: {in_probe:?}"
        );
        let features = detect_video_features(&in_probe);
        assert!(
            features.contains(&FeatureId::SpatialAudio),
            "spatial audio не распознан: {features:?}"
        );

        let preserve_settings = svt_fast(
            BitDepth::Eight,
            Container::Mkv,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        let preserved = dir.path().join("spatial-preserved.mkv");
        convert_video(
            &host_ffmpeg(),
            &input,
            &preserved,
            &preserve_settings,
            &options_320x240(),
        )
        .unwrap();
        let preserved_probe = probe_path(&preserved);
        assert_eq!(preserved_probe.audio_codecs, vec!["aac".to_owned()]);
        assert!(preserved_probe.audio_channels.iter().any(|c| *c > 2));
        assert!(detect_video_features(&preserved_probe).contains(&FeatureId::SpatialAudio));
        verify_video_output(&host_ffmpeg(), &input, &preserved, &preserve_settings).unwrap();

        // Preserve + Opus → Incompatible + Preserve блокируется планом.
        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::SpatialAudio, FeaturePolicy::Remove);
        let opus_settings = svt_fast(
            BitDepth::Eight,
            Container::Mkv,
            AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 64,
            },
        );
        let blocked = dir.path().join("spatial-blocked.mkv");
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &blocked,
            &opus_settings,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::FeatureBlocked(_)), "{err:?}");
        assert!(!blocked.exists());

        // Remove + Opus → downmix в стерео, post-probe подтверждает отсутствие spatial.
        let remove_settings = VideoSettings {
            feature_policies: policies.clone(),
            ..opus_settings
        };
        let removed = dir.path().join("spatial-removed.mkv");
        convert_video(
            &host_ffmpeg(),
            &input,
            &removed,
            &remove_settings,
            &options_320x240(),
        )
        .unwrap();
        let removed_probe = probe_path(&removed);
        assert_eq!(removed_probe.audio_codecs, vec!["opus".to_owned()]);
        assert!(removed_probe.audio_channels.iter().all(|c| *c <= 2));
        assert!(!detect_video_features(&removed_probe).contains(&FeatureId::SpatialAudio));
        verify_video_output(&host_ffmpeg(), &input, &removed, &remove_settings).unwrap();

        // Remove + Copy → Unsupported (downmix без перекодирования невозможен).
        let remove_copy_settings = VideoSettings {
            feature_policies: policies,
            ..preserve_settings
        };
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &dir.path().join("spatial-copy.mkv"),
            &remove_copy_settings,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::Unsupported(_)), "{err:?}");
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 16: feature_preservation)"]
    fn feature_preservation_multi_audio_subtitles_chapters_remove() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_multi_track_mkv(dir.path());
        let in_probe = probe_path(&input);
        let features = detect_video_features(&in_probe);
        for expected in [
            FeatureId::MultiAudioTracks,
            FeatureId::Subtitles,
            FeatureId::Chapters,
        ] {
            assert!(
                features.contains(&expected),
                "нет {expected:?}: {features:?}"
            );
        }

        let preserve_settings = svt_fast(
            BitDepth::Eight,
            Container::Mkv,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        let preserved = dir.path().join("multi-preserved.mkv");
        convert_video(
            &host_ffmpeg(),
            &input,
            &preserved,
            &preserve_settings,
            &options_320x240(),
        )
        .unwrap();
        let preserved_probe = probe_path(&preserved);
        assert_eq!(preserved_probe.audio_codecs.len(), 2);
        assert_eq!(preserved_probe.subtitle_codecs, vec!["subrip".to_owned()]);
        assert_eq!(preserved_probe.chapters, 1);
        verify_video_output(&host_ffmpeg(), &input, &preserved, &preserve_settings).unwrap();

        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::MultiAudioTracks, FeaturePolicy::Remove);
        policies.insert(FeatureId::Subtitles, FeaturePolicy::Remove);
        policies.insert(FeatureId::Chapters, FeaturePolicy::Remove);
        let remove_settings = VideoSettings {
            feature_policies: policies,
            ..preserve_settings
        };
        let removed = dir.path().join("multi-removed.mkv");
        convert_video(
            &host_ffmpeg(),
            &input,
            &removed,
            &remove_settings,
            &options_320x240(),
        )
        .unwrap();
        let removed_probe = probe_path(&removed);
        assert_eq!(removed_probe.video_codec.as_deref(), Some("av1"));
        assert_eq!(removed_probe.audio_codecs.len(), 1);
        assert!(removed_probe.subtitle_codecs.is_empty());
        assert_eq!(removed_probe.chapters, 0);
        let removed_features = detect_video_features(&removed_probe);
        for absent in [
            FeatureId::MultiAudioTracks,
            FeatureId::Subtitles,
            FeatureId::Chapters,
        ] {
            assert!(!removed_features.contains(&absent));
        }
        verify_video_output(&host_ffmpeg(), &input, &removed, &remove_settings).unwrap();
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host; шаг 16: feature_preservation)"]
    fn feature_preservation_cover_art_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_cover_mp4(dir.path());
        let in_probe = probe_path(&input);
        assert_eq!(in_probe.video_streams, 1);
        assert_eq!(in_probe.cover_stream_indices.len(), 1);
        assert!(detect_video_features(&in_probe).contains(&FeatureId::CoverArt));

        let settings = svt_fast(
            BitDepth::Eight,
            Container::Mp4,
            AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
        );
        let preserved = dir.path().join("cover-preserved.mp4");
        convert_video(
            &host_ffmpeg(),
            &input,
            &preserved,
            &settings,
            &options_320x240(),
        )
        .unwrap();
        let preserved_probe = probe_path(&preserved);
        assert_eq!(preserved_probe.cover_stream_indices.len(), 1);
        assert!(detect_video_features(&preserved_probe).contains(&FeatureId::CoverArt));
        verify_video_output(&host_ffmpeg(), &input, &preserved, &settings).unwrap();

        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::CoverArt, FeaturePolicy::Remove);
        let remove_settings = VideoSettings {
            feature_policies: policies.clone(),
            ..settings.clone()
        };
        let removed = dir.path().join("cover-removed.mp4");
        convert_video(
            &host_ffmpeg(),
            &input,
            &removed,
            &remove_settings,
            &options_320x240(),
        )
        .unwrap();
        let removed_probe = probe_path(&removed);
        assert!(removed_probe.cover_stream_indices.is_empty());
        assert!(!detect_video_features(&removed_probe).contains(&FeatureId::CoverArt));
        verify_video_output(&host_ffmpeg(), &input, &removed, &remove_settings).unwrap();

        // Preserve обложки в MKV не реализовано → typed Unsupported.
        let mkv_preserve = VideoSettings {
            container: Container::Mkv,
            ..settings
        };
        let err = convert_video(
            &host_ffmpeg(),
            &input,
            &dir.path().join("cover.mkv"),
            &mkv_preserve,
            &options_320x240(),
        )
        .unwrap_err();
        assert!(matches!(err, VideoError::Unsupported(_)), "{err:?}");
    }

    #[test]
    #[ignore = "шаг 16: feature_preservation (HDR10+/DV политика без реальной фикстуры)"]
    fn feature_preservation_hdr10plus_dolby_vision_policy() {
        let base = VideoProbe {
            format_name: Some("mov,mp4".to_owned()),
            duration_s: Some(2.0),
            video_streams: 1,
            video_codec: Some("h264".to_owned()),
            width: Some(320),
            height: Some(240),
            pix_fmt: Some("yuv420p".to_owned()),
            frame_count: 48,
            color_transfer: Some("smpte2084".to_owned()),
            color_primaries: Some("bt2020".to_owned()),
            color_space: Some("bt2020nc".to_owned()),
            video_side_data_types: vec![
                "Mastering display metadata".to_owned(),
                "Content light level metadata".to_owned(),
                "HDR10+ Dynamic Metadata (SMPTE 2094-40)".to_owned(),
                "DOVI configuration record".to_owned(),
            ],
            audio_codecs: vec!["aac".to_owned()],
            audio_stream_indices: vec![1],
            audio_channels: vec![2],
            audio_layouts: vec!["stereo".to_owned()],
            ..VideoProbe::default()
        };
        let settings = VideoSettings {
            encoder: VideoEncoder::SvtAv1,
            container: Container::Mp4,
            rate: VideoRate::Crf { crf: 30 },
            bit_depth: BitDepth::Ten,
            audio: AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        };
        let features = detect_video_features(&base);
        assert!(features.contains(&FeatureId::Hdr10Plus));
        assert!(features.contains(&FeatureId::DolbyVision));
        assert!(features.contains(&FeatureId::ColorTagsMastering));
        let err = plan_video(&base, &settings).unwrap_err();
        assert!(matches!(err, VideoError::FeatureBlocked(_)), "{err:?}");

        let mut policies = std::collections::BTreeMap::new();
        policies.insert(FeatureId::Hdr10Plus, FeaturePolicy::Remove);
        policies.insert(FeatureId::DolbyVision, FeaturePolicy::Remove);
        let remove_settings = VideoSettings {
            feature_policies: policies,
            ..settings
        };
        let plan = plan_video(&base, &remove_settings).unwrap();
        assert!(
            plan.entries
                .iter()
                .any(|e| e.feature == FeatureId::Hdr10Plus
                    && e.outcome == shrink_core::FeatureOutcome::Removed)
        );
        // Без реального HDR10+/DV-потока проверяем только политику плана;
        // фактическая конвертация/удаление таких метаданных — ручной чек-лист.
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host)"]
    fn cancel_kills_process_and_reports_failure() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 8, "640x360");
        let output = dir.path().join("out.mkv");
        let settings = VideoSettings {
            container: Container::Mkv,
            rate: VideoRate::Crf { crf: 34 },
            preset: 8,
            bit_depth: shrink_core::BitDepth::Eight,
            audio: AudioSettings {
                codec: AudioCodec::Opus,
                bitrate_kbps: 48,
            },
            ..VideoSettings::default()
        };
        let opts = VideoRunOptions {
            threads: 1,
            soc_profile: SocProfile::Generic,
            input_width: 640,
            input_height: 360,
        };
        let mut process = spawn_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        let _ = process.stdout().recv_timeout(Duration::from_secs(20));
        process.cancel().unwrap();
        let outcome = process.wait().unwrap();
        assert!(
            !outcome.success,
            "отменённый процесс не должен быть успешным"
        );
        // Частичный файл удаляет вызывающая сторона (здесь проверяем, что это возможно).
        let _ = std::fs::remove_file(&output);
    }

    #[test]
    #[ignore = "требует ffmpeg с libsvtav1 (host)"]
    fn soc_tuning_profile_params_work_on_real_encoder() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 1, "320x240");
        let output = dir.path().join("out.mp4");
        let settings = video_preset(VideoPresetId::Balanced);
        let opts = VideoRunOptions {
            threads: 4,
            soc_profile: SocProfile::Snapdragon8Elite,
            input_width: 3840,
            input_height: 2160,
        };
        let r = convert_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        assert!(r.bytes > 0);
        let video = probe(&output, "stream=codec_name", "v:0");
        assert!(video.contains("codec_name=av1"), "{video}");
    }
    #[test]
    #[ignore = "требует ffmpeg с libaom-av1 (host); реальный бюджет потоков"]
    fn power_threads_encoder_workers_and_args_respect_budget() {
        use crate::build_video_args;

        let dir = tempfile::tempdir().unwrap();
        let input = make_clip(dir.path(), "in.mp4", 5, "640x360");
        let output = dir.path().join("out.mp4");
        let settings = VideoSettings {
            encoder: VideoEncoder::AomAv1,
            container: Container::Mp4,
            rate: VideoRate::Crf { crf: 38 },
            preset: 8,
            bit_depth: BitDepth::Eight,
            film_grain: 0,
            denoise: 0,
            sharpen: 0,
            deband: false,
            audio: AudioSettings {
                codec: AudioCodec::Copy,
                bitrate_kbps: 128,
            },
            ..VideoSettings::default()
        };
        let budget = 2u32;
        let opts = VideoRunOptions {
            threads: budget,
            soc_profile: SocProfile::Generic,
            input_width: 640,
            input_height: 360,
        };
        let args = build_video_args(&input, &output, &settings, &opts).unwrap();
        let joined = args.join(" ");
        assert!(joined.contains("-threads 2"), "{joined}");
        assert!(joined.contains("-filter_threads 2"), "{joined}");
        assert!(joined.contains("-filter_complex_threads 2"), "{joined}");

        let mut process = spawn_video(&host_ffmpeg(), &input, &output, &settings, &opts).unwrap();
        let pid = process.pid();
        let deadline = Instant::now() + Duration::from_secs(45);
        let mut progress = FfmpegProgress::default();
        let mut max_total_tasks = 0usize;
        let mut max_encoder_tasks = 0usize;
        while Instant::now() < deadline {
            let line = process
                .stdout()
                .recv_timeout(Duration::from_millis(100))
                .unwrap_or_default();
            if !line.is_empty() {
                progress.apply_line(&line);
                if progress.finished {
                    break;
                }
            }
            let task_dir = format!("/proc/{pid}/task");
            let Ok(entries) = std::fs::read_dir(&task_dir) else {
                break;
            };
            let mut total = 0usize;
            let mut encoder = 0usize;
            for entry in entries.flatten() {
                total += 1;
                let comm = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
                let name = comm.trim();
                if name == "enc0:0:libaom-a" || name.starts_with("aom enc worker") {
                    encoder += 1;
                }
            }
            max_total_tasks = max_total_tasks.max(total);
            max_encoder_tasks = max_encoder_tasks.max(encoder);
        }
        let result =
            finish_video(&mut process, &output, settings.container, settings.encoder).unwrap();
        assert!(result.bytes > 0);
        verify_video_output(&host_ffmpeg(), &input, &output, &settings).unwrap();
        // На host-сборке FFmpeg 8 есть фиксированный пул служебных потоков (не зависит
        // от -threads); бюджет ограничивает потоки кодера. Проверяем именно их и
        // логируем общий /proc/<pid>/task для прозрачности.
        assert!(
            max_encoder_tasks > 0,
            "не удалось пронаблюдать потоки кодера (max_total={max_total_tasks})"
        );
        assert!(
            max_encoder_tasks <= budget as usize + 1,
            "потоки кодера {max_encoder_tasks} > бюджета {budget} (max_total={max_total_tasks})"
        );
        assert!(max_total_tasks > 0);
        eprintln!(
            "power_threads: budget={budget}, max_encoder_tasks={max_encoder_tasks}, max_total_tasks={max_total_tasks} (host FFmpeg fixed pool)"
        );
    }
}
