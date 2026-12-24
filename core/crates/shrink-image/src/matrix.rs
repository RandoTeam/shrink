//! Матрица форматов и host-интеграционные тесты (запускаются с `--ignored`).
//! Требуют `SHRINK_FFMPEG` или `native/host/bin/ffmpeg`.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use shrink_core::model::{PhotoCodec, PhotoSettings, Resize};

    use crate::convert_photo;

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

    fn make_fixture(dir: &Path) -> PathBuf {
        // Тестовое изображение с шумом/деталями: 640x480 PNG.
        let out = dir.join("source.png");
        let status = Command::new(host_ffmpeg())
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=640x480:rate=1,noise=alls=12:allf=t+u",
                "-frames:v",
                "1",
                out.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success(), "не удалось создать фикстуру");
        out
    }

    fn probe_codec_and_size(path: &Path) -> (String, u32, u32) {
        let out = Command::new(host_ffprobe())
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name,width,height",
                "-of",
                "csv=p=0",
            ])
            .arg(path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "ffprobe: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.trim().lines().next().expect("нет потока").to_owned();
        let parts: Vec<&str> = line.split(',').collect();
        let codec = parts.first().unwrap_or(&"").to_string();
        let (w, h) = if parts.len() >= 3 {
            (parts[1].parse().unwrap_or(0), parts[2].parse().unwrap_or(0))
        } else {
            // ffprobe может вернуть codec,width,height в разном порядке — используем JSON-фолбэк.
            let out = Command::new(host_ffprobe())
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=codec_name,width,height",
                    "-of",
                    "default=nw=1",
                ])
                .arg(path)
                .output()
                .unwrap();
            let t = String::from_utf8_lossy(&out.stdout);
            let get = |key: &str| -> u32 {
                t.lines()
                    .find_map(|l| l.strip_prefix(&format!("{key}=")))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0)
            };
            (get("width"), get("height"))
        };
        (codec, w, h)
    }

    #[test]
    #[ignore = "требует ffmpeg с libjxl/libaom/libwebp (host)"]
    fn converts_to_jxl_avif_webp_jpeg_png_and_resizes() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_fixture(dir.path());
        let ffmpeg = host_ffmpeg();
        let cases: &[(PhotoCodec, &str, &str)] = &[
            (PhotoCodec::Jxl, "out.jxl", "jpegxl"),
            (PhotoCodec::Avif, "out.avif", "av1"),
            (PhotoCodec::Webp, "out.webp", "webp"),
            (PhotoCodec::Jpeg, "out.jpg", "mjpeg"),
            (PhotoCodec::Png, "out.png", "png"),
        ];
        for (codec, filename, expected_probe) in cases {
            let output = dir.path().join(filename);
            let settings = PhotoSettings {
                codec: *codec,
                quality: 82,
                effort: 5,
                ..PhotoSettings::default()
            };
            let result = convert_photo(&ffmpeg, &input, &output, &settings, 2)
                .unwrap_or_else(|e| panic!("{filename}: {e}"));
            assert!(result.bytes > 0, "{filename}: пустой файл");
            assert_eq!(result.codec, *codec);
            let (probe_codec, w, h) = probe_codec_and_size(&output);
            assert_eq!((w, h), (640, 480), "{filename}: размер");
            assert!(
                probe_codec.contains(expected_probe),
                "{filename}: ожидался кодек {expected_probe}, получено {probe_codec}"
            );
        }

        // Ресайз 320x240.
        let resized = dir.path().join("resized.webp");
        let settings = PhotoSettings {
            codec: PhotoCodec::Webp,
            quality: 80,
            resize: Resize {
                width: Some(320),
                height: Some(240),
            },
            ..PhotoSettings::default()
        };
        convert_photo(&ffmpeg, &input, &resized, &settings, 2).unwrap();
        let (_, w, h) = probe_codec_and_size(&resized);
        assert_eq!((w, h), (320, 240));
    }

    #[test]
    #[ignore = "требует ffmpeg с libjxl (host)"]
    fn lossless_jxl_produces_file() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_fixture(dir.path());
        let output = dir.path().join("lossless.jxl");
        let settings = PhotoSettings {
            codec: PhotoCodec::Jxl,
            lossless: true,
            effort: 3,
            ..PhotoSettings::default()
        };
        let r = convert_photo(&host_ffmpeg(), &input, &output, &settings, 2).unwrap();
        assert!(r.bytes > 0);
        let (codec, w, h) = probe_codec_and_size(&output);
        assert!(
            codec.contains("jxl") || codec.contains("jpegxl"),
            "codec={codec}"
        );
        assert_eq!((w, h), (640, 480));
    }

    #[test]
    #[ignore = "требует ffmpeg (host)"]
    fn unsupported_codec_returns_error_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let input = make_fixture(dir.path());
        let output = dir.path().join("out.heic");
        let settings = PhotoSettings {
            codec: PhotoCodec::Heic,
            ..PhotoSettings::default()
        };
        let err = convert_photo(&host_ffmpeg(), &input, &output, &settings, 2).unwrap_err();
        assert!(err.to_string().contains("HEIC"));
    }
}
