#!/usr/bin/env bash
# Host-бенчмарк качества Shrink (шаг 17 плана):
# синтетический корпус (резкость, шум, крупное фото, 16-bit HDR, зерно, анимация,
# тёмная сцена, 10-bit HDR10), кодирование фото-кандидатов JXL/AVIF/WebP/JPEG/PNG
# (+ HEVC host-эталон) и видео-пресетов AV1 «Плёночный архив»/«Баланс»/«Максимум»/
# «Пользовательский» (+ HEVC host-эталон), метрики SSIM/PSNR (ffmpeg ssim/psnr),
# VMAF при наличии libvmaf, размеры, A/B контактные листы, пороги из TOML и отчёт
# docs/quality-report.md + build/quality-report/{metrics.json,sheets}.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "quality-bench: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi
if ! python3 -c 'import tomllib' >/dev/null 2>&1; then
  echo "quality-bench: нужен python3 с tomllib (3.11+)" >&2
  exit 1
fi
export SHRINK_QUALITY_ROOT="$ROOT"
export SHRINK_QUALITY_FFMPEG="$FFMPEG"
export SHRINK_QUALITY_FFPROBE="$FFPROBE"

python3 - <<'PY'
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(os.environ["SHRINK_QUALITY_ROOT"])
FFMPEG = os.environ["SHRINK_QUALITY_FFMPEG"]
FFPROBE = os.environ["SHRINK_QUALITY_FFPROBE"]
CONFIG_PATH = ROOT / "scripts/quality-bench.toml"


def run(cmd, check=True):
    proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if check and proc.returncode != 0:
        raise RuntimeError(
            f"команда завершилась с кодом {proc.returncode}: {' '.join(cmd)}\n"
            f"stderr: {proc.stderr[-4000:]}"
        )
    return proc


def ffmpeg(arguments, check=True):
    return run([FFMPEG, "-hide_banner", "-nostats", "-y", *arguments], check=check)


def probe(args):
    return run([FFPROBE, "-v", "error", *args])


with CONFIG_PATH.open("rb") as fh:
    cfg = tomllib.load(fh)

thresholds = cfg["thresholds"]
threads = str(cfg.get("threads", 4))
report_path = ROOT / cfg["report_path"]
json_path = ROOT / cfg["json_path"]
sheets_dir = ROOT / cfg["sheets_dir"]
sheets_dir.mkdir(parents=True, exist_ok=True)
json_path.parent.mkdir(parents=True, exist_ok=True)

encoders_out = run([FFMPEG, "-hide_banner", "-encoders"]).stdout
filters_out = run([FFMPEG, "-hide_banner", "-filters"]).stdout
ffmpeg_version = run([FFMPEG, "-version"]).stdout.splitlines()[0]
has_vmaf = bool(re.search(r"\blibvmaf\b", filters_out))


def has_encoder(name):
    return bool(re.search(rf"\b{re.escape(name)}\b", encoders_out))


missing_required = [
    enc
    for enc in ["libjxl", "libaom-av1", "libwebp", "mjpeg", "png", "libsvtav1"]
    if not has_encoder(enc)
]
if missing_required:
    print(f"quality-bench: в host ffmpeg отсутствуют обязательные энкодеры: {missing_required}", file=sys.stderr)
    sys.exit(1)
if not re.search(r"\bssim\b", filters_out) or not re.search(r"\bpsnr\b", filters_out):
    print("quality-bench: в host ffmpeg нет фильтров ssim/psnr", file=sys.stderr)
    sys.exit(1)


def photo_encoder_args(candidate):
    codec = candidate["codec"]
    q = int(candidate.get("quality", 90))
    effort = int(candidate.get("effort", 4))
    lossless = bool(candidate.get("lossless", False))
    ext = candidate["ext"]
    if codec == "jxl":
        distance = 0.0 if lossless else max(0.0, min(15.0, (100.0 - q) * 0.1))
        return ["-c:v", "libjxl", "-effort", str(max(1, min(9, effort))), "-distance", f"{distance:.2f}", f"out.{ext}"]
    if codec == "avif":
        crf = 0 if lossless else round(max(0.0, min(63.0, 8.0 + (100.0 - q) * 0.6)))
        cpu = max(0, min(8, 9 - effort))
        return [
            "-c:v", "libaom-av1", "-crf", str(crf), "-b:v", "0", "-cpu-used", str(cpu),
            "-row-mt", "1", "-pix_fmt", "yuv420p", "-frames:v", "1", "-f", "avif", f"out.{ext}",
        ]
    if codec == "webp":
        return [
            "-c:v", "libwebp", "-quality", str(max(0, min(100, q))),
            "-lossless", "1" if lossless else "0", "-compression_level", str(max(0, min(6, effort))),
            f"out.{ext}",
        ]
    if codec == "jpeg":
        qscale = round(max(2.0, min(31.0, 31.0 - q * 0.29)))
        return ["-c:v", "mjpeg", "-q:v", str(qscale), "-pix_fmt", "yuvj420p", "-frames:v", "1", f"out.{ext}"]
    if codec == "png":
        return ["-c:v", "png", "-compression_level", str(max(0, min(9, effort))), f"out.{ext}"]
    if codec == "hevc":
        return [
            "-c:v", "libx265", "-preset", "ultrafast", "-crf", str(max(0, min(51, q))),
            "-pix_fmt", "yuv420p", "-frames:v", "1", "-an", "-f", "mp4", f"out.{ext}",
        ]
    raise RuntimeError(f"неизвестный фото-кодек {codec}")


def video_filter_chain(preset):
    parts = []
    denoise = int(preset.get("denoise", 0))
    if denoise == 1:
        parts.append("nlmeans=s=1.0:p=5:r=7")
    elif denoise == 2:
        parts.append("nlmeans=s=2.0:p=5:r=9")
    elif denoise == 3:
        parts.append("nlmeans=s=3.0:p=7:r=11")
    if bool(preset.get("deband", False)):
        parts.append("deband=1thr=0.02:2thr=0.02:3thr=0.02")
    sharpen = int(preset.get("sharpen", 0))
    if sharpen == 1:
        parts.append("unsharp=5:5:0.5:5:5:0.0")
    elif sharpen == 2:
        parts.append("unsharp=5:5:0.8:5:5:0.0")
    elif sharpen == 3:
        parts.append("unsharp=7:7:1.0:7:7:0.0")
    return ",".join(parts)


def video_encoder_args(preset, case):
    encoder = preset["encoder"]
    container = preset["container"]
    bit_depth = int(preset.get("bit_depth", 10))
    pix_fmt = "yuv420p10le" if bit_depth == 10 else "yuv420p"
    args = ["-an"]
    chain = video_filter_chain(preset)
    if chain:
        args += ["-vf", chain]
    if encoder == "libsvtav1":
        args += [
            "-c:v", "libsvtav1", "-preset", str(preset["preset"]), "-crf", str(preset["crf"]),
            "-pix_fmt", pix_fmt, "-threads", threads,
        ]
        film_grain = int(preset.get("film_grain", 0))
        if film_grain > 0:
            args += ["-svtav1-params", f"film-grain={min(100, film_grain)}:film-grain-denoise=0"]
    elif encoder == "libx265":
        args += [
            "-c:v", "libx265", "-preset", str(preset.get("preset", "ultrafast")),
            "-crf", str(preset["crf"]), "-pix_fmt", pix_fmt, "-threads", threads,
        ]
    else:
        raise RuntimeError(f"неизвестный видео-энкодер {encoder}")
    if case.get("hdr10"):
        args += ["-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-color_range", "tv"]
    if container == "mkv":
        args += ["-f", "matroska", "out.mkv"]
    else:
        args += ["-movflags", "+faststart", "-f", "mp4", "out.mp4"]
    return args


def parse_ssim(stderr):
    match = re.search(r"SSIM\s+.*?All:([0-9]*\.?[0-9]+)", stderr)
    if not match:
        match = re.search(r"All:([0-9]*\.?[0-9]+)", stderr)
    if not match:
        raise RuntimeError(f"не удалось разобрать SSIM: {stderr[-1500:]}")
    return float(match.group(1))


def parse_psnr(stderr):
    match = re.search(r"average:([0-9]*\.?[0-9]+|inf)", stderr)
    if not match:
        raise RuntimeError(f"не удалось разобрать PSNR: {stderr[-1500:]}")
    value = match.group(1)
    return math.inf if value == "inf" else float(value)


def measure_metrics(encoded, reference, photo):
    limit = ["-frames:v", "1"] if photo else []
    # Фото-метрики нормализуем в RGB24 (JXL декодируется в RGB, остальные в YUV;
    # иначе SSIM/PSNR сравнивали бы разные цветовые пространства).
    graph_ssim = (
        "[0:v]format=rgb24[a];[1:v]format=rgb24[b];[a][b]ssim"
        if photo
        else "[0:v][1:v]ssim"
    )
    graph_psnr = (
        "[0:v]format=rgb24[a];[1:v]format=rgb24[b];[a][b]psnr"
        if photo
        else "[0:v][1:v]psnr"
    )
    ssim_proc = ffmpeg(
        ["-i", str(encoded), "-i", str(reference), "-lavfi", graph_ssim, *limit, "-f", "null", "-"],
        check=False,
    )
    if ssim_proc.returncode != 0:
        raise RuntimeError(f"ffmpeg ssim ошибка: {error_tail(ssim_proc.stderr)}")
    ssim = parse_ssim(ssim_proc.stderr)
    psnr_proc = ffmpeg(
        ["-i", str(encoded), "-i", str(reference), "-lavfi", graph_psnr, *limit, "-f", "null", "-"],
        check=False,
    )
    if psnr_proc.returncode != 0:
        raise RuntimeError(f"ffmpeg psnr ошибка: {error_tail(psnr_proc.stderr)}")
    psnr = parse_psnr(psnr_proc.stderr)
    vmaf = None
    if has_vmaf:
        vmaf_log = encoded.parent / (encoded.stem + ".vmaf.json")
        vmaf_proc = ffmpeg(
            [
                "-i", str(encoded), "-i", str(reference),
                "-lavfi", f"[0:v][1:v]libvmaf=log_fmt=json:log_path={vmaf_log}",
                *limit, "-f", "null", "-",
            ],
            check=False,
        )
        if vmaf_proc.returncode != 0 or not vmaf_log.exists():
            raise RuntimeError(f"ffmpeg libvmaf ошибка: {error_tail(vmaf_proc.stderr)}")
        payload = json.loads(vmaf_log.read_text())
        vmaf = float(payload.get("pooled_metrics", {}).get("vmaf", {}).get("mean", 0.0))
    return ssim, psnr, vmaf


def error_tail(stderr, limit=240):
    lines = [line for line in stderr.strip().splitlines() if line.strip()]
    if not lines:
        return "(пустой stderr)"
    tail = " | ".join(lines[-5:])
    return tail[-limit:]


def make_sheet(encoded, reference, target, photo):
    # Первый кадр: слева исходник, справа кандидат; 320px ширина каждого.
    ffmpeg(
        [
            "-i", str(encoded), "-i", str(reference),
            "-filter_complex",
            "[0:v]scale=320:-2,format=rgb24[c];[1:v]scale=320:-2,format=rgb24[r];[r][c]hstack=inputs=2[out]",
            "-map", "[out]", "-frames:v", "1",
            "-update", "1", str(target),
        ]
    )
    if not target.exists() or target.stat().st_size == 0:
        raise RuntimeError(f"не удалось создать A/B лист {target}")


def fmt_size(num):
    return f"{num / 1024:.1f} КиБ" if num >= 1024 else f"{num} Б"


def fmt_psnr(value):
    return "∞" if math.isinf(value) else f"{value:.2f} дБ"


tmp = Path(tempfile.mkdtemp(prefix="shrink-quality-"))
photo_results = []
video_results = []
errors = []

try:
    # --- корпус фото ---
    photo_sources = {}
    for case in cfg["photo_cases"]:
        source = tmp / f"photo_{case['id']}.png"
        ffmpeg(["-loglevel", "error", "-f", "lavfi", "-i", case["filter"], "-frames:v", "1", str(source)])
        photo_sources[case["id"]] = source

    for case in cfg["photo_cases"]:
        source = photo_sources[case["id"]]
        source_size = source.stat().st_size
        for candidate in cfg["photo_candidates"]:
            if candidate.get("host_reference") and not has_encoder("libx265"):
                photo_results.append({
                    "case": case["id"], "candidate": candidate["id"], "title": candidate["title"],
                    "source_size": source_size, "size": None, "ssim": None, "psnr": None,
                    "vmaf": None, "status": "SKIPPED", "note": "нет libx265 в host ffmpeg", "sheet": None,
                })
                continue
            work = tmp / f"p_{case['id']}_{candidate['id']}"
            work.mkdir()
            out = work / f"out.{candidate['ext']}"
            try:
                args = photo_encoder_args(candidate)
                if args[-1].startswith("out."):
                    args[-1] = str(out)
                proc = ffmpeg(
                    ["-loglevel", "error", "-i", str(source), "-threads", threads, *args],
                    check=False,
                )
                if proc.returncode != 0 or not out.exists() or out.stat().st_size == 0:
                    raise RuntimeError(error_tail(proc.stderr))
                ssim, psnr, vmaf = measure_metrics(out, source, photo=True)
                sheet = sheets_dir / f"photo_{case['id']}_{candidate['id']}.png"
                make_sheet(out, source, sheet, photo=True)
                lossless = bool(candidate.get("lossless", False))
                min_ssim = thresholds["lossless_min_ssim"] if lossless else thresholds["photo_min_ssim"]
                min_psnr = thresholds["lossless_min_psnr_db"] if lossless else thresholds["photo_min_psnr_db"]
                ok = ssim >= min_ssim and psnr >= min_psnr
                if vmaf is not None and vmaf < thresholds["vmaf_min"]:
                    ok = False
                photo_results.append({
                    "case": case["id"], "candidate": candidate["id"], "title": candidate["title"],
                    "source_size": source_size, "size": out.stat().st_size,
                    "ssim": ssim, "psnr": psnr, "vmaf": vmaf,
                    "status": "OK" if ok else "FAIL", "note": "",
                    "sheet": str(sheet.relative_to(ROOT)),
                })
            except Exception as exc:  # noqa: BLE001 - отчёт должен зафиксировать ошибку
                errors.append(f"photo {case['id']}/{candidate['id']}: {exc}")
                photo_results.append({
                    "case": case["id"], "candidate": candidate["id"], "title": candidate["title"],
                    "source_size": source_size, "size": None, "ssim": None, "psnr": None,
                    "vmaf": None, "status": "FAIL", "note": str(exc)[:400], "sheet": None,
                })

    # --- корпус видео ---
    video_sources = {}
    for case in cfg["video_cases"]:
        source = tmp / f"video_{case['id']}.mp4"
        args = ["-loglevel", "error", "-f", "lavfi", "-i", case["filter"], "-t", str(case.get("duration", 1))]
        if case.get("hdr10"):
            args += [
                "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
                "-x264-params", "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
                "-color_range", "tv", "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc",
            ]
        else:
            args += ["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p"]
        args += ["-an", str(source)]
        proc = ffmpeg(args, check=False)
        if proc.returncode != 0:
            raise RuntimeError(f"не удалось создать видео-фикстуру {case['id']}: {proc.stderr[-1200:]}")
        video_sources[case["id"]] = source

    for case in cfg["video_cases"]:
        source = video_sources[case["id"]]
        source_size = source.stat().st_size
        for preset in cfg["video_presets"]:
            if preset.get("host_reference") and not has_encoder("libx265"):
                video_results.append({
                    "case": case["id"], "preset": preset["id"], "title": preset["title"],
                    "source_size": source_size, "size": None, "ssim": None, "psnr": None,
                    "vmaf": None, "status": "SKIPPED", "note": "нет libx265 в host ffmpeg", "sheet": None,
                })
                continue
            work = tmp / f"v_{case['id']}_{preset['id']}"
            work.mkdir()
            out_name = "out.mkv" if preset["container"] == "mkv" else "out.mp4"
            out = work / out_name
            try:
                args = video_encoder_args(preset, case)
                args = [str(out) if a == out_name else a for a in args]
                proc = ffmpeg(["-loglevel", "error", "-i", str(source), *args], check=False)
                if proc.returncode != 0 or not out.exists() or out.stat().st_size == 0:
                    raise RuntimeError(error_tail(proc.stderr))
                ssim, psnr, vmaf = measure_metrics(out, source, photo=False)
                sheet = sheets_dir / f"video_{case['id']}_{preset['id']}.png"
                make_sheet(out, source, sheet, photo=False)
                ok = (
                    ssim >= thresholds["video_min_ssim"]
                    and psnr >= thresholds["video_min_psnr_db"]
                    and (vmaf is None or vmaf >= thresholds["vmaf_min"])
                )
                video_results.append({
                    "case": case["id"], "preset": preset["id"], "title": preset["title"],
                    "source_size": source_size, "size": out.stat().st_size,
                    "ssim": ssim, "psnr": psnr, "vmaf": vmaf,
                    "status": "OK" if ok else "FAIL", "note": "",
                    "sheet": str(sheet.relative_to(ROOT)),
                })
            except Exception as exc:  # noqa: BLE001
                errors.append(f"video {case['id']}/{preset['id']}: {exc}")
                video_results.append({
                    "case": case["id"], "preset": preset["id"], "title": preset["title"],
                    "source_size": source_size, "size": None, "ssim": None, "psnr": None,
                    "vmaf": None, "status": "FAIL", "note": str(exc)[:400], "sheet": None,
                })

    if not has_vmaf and thresholds.get("vmaf_required", False):
        errors.append("VMAF обязателен в конфиге, но фильтр libvmaf отсутствует в host FFmpeg")

    failed = [r for r in photo_results + video_results if r["status"] == "FAIL"]
    passed = not errors and not failed
    payload = {
        "schema": 1,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "ffmpeg": ffmpeg_version,
        "has_libvmaf": has_vmaf,
        "thresholds": thresholds,
        "passed": passed,
        "photo": photo_results,
        "video": video_results,
        "errors": errors,
    }
    json_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n")

    # --- отчёт Markdown ---
    lines = []
    lines.append("# Отчёт quality-bench")
    lines.append("")
    lines.append(f"Сгенерировано: {datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M UTC')}  ")
    lines.append(f"Host FFmpeg: `{ffmpeg_version}`  ")
    lines.append(f"VMAF (libvmaf): {'доступен' if has_vmaf else 'SKIPPED — фильтр libvmaf отсутствует в host FFmpeg (порог не применялся)'}")
    lines.append("")
    lines.append(f"**Итог:** {'PASS' if passed else 'FAIL'}"
                 f" — фото-замеров: {sum(1 for r in photo_results if r['status'] in ('OK','FAIL'))},"
                 f" видео-замеров: {sum(1 for r in video_results if r['status'] in ('OK','FAIL'))},"
                 f" FAIL: {len(failed)}, ошибок: {len(errors)}.")
    lines.append("")
    lines.append("## Пороги (`scripts/quality-bench.toml`)")
    lines.append("")
    lines.append("| Порог | Значение |")
    lines.append("|---|---:|")
    lines.append(f"| photo_min_ssim | {thresholds['photo_min_ssim']} |")
    lines.append(f"| photo_min_psnr_db | {thresholds['photo_min_psnr_db']} |")
    lines.append(f"| lossless_min_ssim | {thresholds['lossless_min_ssim']} |")
    lines.append(f"| lossless_min_psnr_db | {thresholds['lossless_min_psnr_db']} |")
    lines.append(f"| video_min_ssim | {thresholds['video_min_ssim']} |")
    lines.append(f"| video_min_psnr_db | {thresholds['video_min_psnr_db']} |")
    lines.append(f"| vmaf_min | {thresholds['vmaf_min']} (required={thresholds.get('vmaf_required', False)}) |")
    lines.append("")
    lines.append("## Фото-кандидаты и пресеты")
    lines.append("")
    lines.append("| id | Название | Кодек | Параметры |")
    lines.append("|---|---|---|---|")
    for c in cfg["photo_candidates"]:
        params = f"quality={c.get('quality')}, effort={c.get('effort')}, lossless={c.get('lossless', False)}"
        if c.get("host_reference"):
            params += " (host-эталон, в приложении HEVC/HEIC-кодирование Unsupported)"
        lines.append(f"| `{c['id']}` | {c['title']} | {c['codec']} | {params} |")
    lines.append("")
    lines.append("### Видео-пресеты (AV1 SVT-AV1) и host-эталон")
    lines.append("")
    lines.append("| id | Название | Энкодер | Контейнер | preset | CRF | bit_depth | grain | denoise | sharpen | deband |")
    lines.append("|---|---|---|---|---:|---:|---:|---:|---:|---:|---|")
    for p in cfg["video_presets"]:
        note = " (host-эталон)" if p.get("host_reference") and "host-эталон" not in p["title"] else ""
        lines.append(
            f"| `{p['id']}` | {p['title']}{note} | {p['encoder']} | {p['container']} | {p['preset']} | "
            f"{p['crf']} | {p['bit_depth']} | {p.get('film_grain',0)} | {p.get('denoise',0)} | "
            f"{p.get('sharpen',0)} | {bool(p.get('deband', False))} |"
        )
    lines.append("")
    lines.append("## Фото: SSIM/PSNR/размер против исходного синтетического корпуса")
    lines.append("")
    lines.append("| Кейс | Кандидат | Размер | Доля от исходника | SSIM | PSNR | VMAF | Статус | A/B лист |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---|---|")
    for r in photo_results:
        if r["size"] is None:
            lines.append(f"| {r['case']} | `{r['candidate']}` | — | — | — | — | — | {r['status']} ({r['note']}) | — |")
        else:
            ratio = r["size"] / r["source_size"] if r["source_size"] else 0.0
            vmaf = "—" if r["vmaf"] is None else f"{r['vmaf']:.2f}"
            sheet = f"[лист]({os.path.relpath(ROOT / r['sheet'], report_path.parent)})"
            lines.append(
                f"| {r['case']} | `{r['candidate']}` ({r['title']}) | {fmt_size(r['size'])} | {ratio:.3f} | "
                f"{r['ssim']:.4f} | {fmt_psnr(r['psnr'])} | {vmaf} | {r['status']} | {sheet} |"
            )
    lines.append("")
    lines.append("## Видео: SSIM/PSNR/размер против исходного синтетического корпуса")
    lines.append("")
    lines.append("| Кейс | Пресет | Размер | Доля от исходника | SSIM | PSNR | VMAF | Статус | A/B лист |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---|---|")
    for r in video_results:
        if r["size"] is None:
            lines.append(f"| {r['case']} | `{r['preset']}` | — | — | — | — | — | {r['status']} ({r['note']}) | — |")
        else:
            ratio = r["size"] / r["source_size"] if r["source_size"] else 0.0
            vmaf = "—" if r["vmaf"] is None else f"{r['vmaf']:.2f}"
            sheet = f"[лист]({os.path.relpath(ROOT / r['sheet'], report_path.parent)})"
            lines.append(
                f"| {r['case']} | `{r['preset']}` ({r['title']}) | {fmt_size(r['size'])} | {ratio:.3f} | "
                f"{r['ssim']:.4f} | {fmt_psnr(r['psnr'])} | {vmaf} | {r['status']} | {sheet} |"
            )
    lines.append("")
    lines.append("## Корпус")
    lines.append("")
    lines.append("- Фото: " + ", ".join(f"`{c['id']}` ({c['title']})" for c in cfg["photo_cases"]))
    lines.append("- Видео: " + ", ".join(f"`{c['id']}` ({c['title']})" for c in cfg["video_cases"]))
    lines.append("")
    lines.append("## Честные ограничения")
    lines.append("")
    lines.append("- VMAF считается только при наличии фильтра `libvmaf` в host FFmpeg; в текущей сборке его нет — в таблицах `—`, SKIPPED, порог `vmaf_required=false`. Это не имитация VMAF.")
    lines.append("- HEVC (`libx265`) — только host-эталон для сравнения; в приложении HEVC/HEIC-кодирование `Unsupported` (шаг 11.2), в поставку не входит.")
    lines.append("- Корпус синтетический (lavfi), метрики SSIM/PSNR против исходника; фото-метрики нормализованы в RGB24 (JXL декодируется в RGB, остальные в YUV — сравнение в одном пространстве); фильтры пресетов (nlmeans/deband/unsharp/film grain) меняют картинку, поэтому их SSIM/PSNR ниже «чистого» кодека — это фактическое поведение пресета.")
    lines.append("- A/B листы содержат первый кадр (слева исходник, справа кандидат): `build/quality-report/sheets/*.png`; JSON с числами: `build/quality-report/metrics.json`.")
    if errors:
        lines.append("")
        lines.append("## Ошибки")
        lines.append("")
        for err in errors:
            lines.append(f"- {err[:800]}")
        for r in failed:
            if r.get("note"):
                lines.append(f"- {r['case']}/{r.get('candidate') or r.get('preset')}: {r['note']}")
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text("\n".join(lines) + "\n")

    # краткий вывод в stdout
    print(f"OK photo corpus: {len(cfg['photo_cases'])} кейсов × {len(cfg['photo_candidates'])} кандидатов, "
          f"OK/FAIL={sum(1 for r in photo_results if r['status']=='OK')}/{sum(1 for r in photo_results if r['status']=='FAIL')}")
    print(f"OK video corpus: {len(cfg['video_cases'])} кейсов × {len(cfg['video_presets'])} пресетов, "
          f"OK/FAIL={sum(1 for r in video_results if r['status']=='OK')}/{sum(1 for r in video_results if r['status']=='FAIL')}")
    print(f"VMAF: {'measured' if has_vmaf else 'SKIPPED (libvmaf отсутствует в host FFmpeg)'}")
    print(f"report: {report_path.relative_to(ROOT)}, json: {json_path.relative_to(ROOT)}, sheets: {sheets_dir.relative_to(ROOT)}")
    if not passed:
        for r in failed:
            print(f"FAIL {r['case']}/{r.get('candidate') or r.get('preset')}: {r.get('note') or ('ssim=%s psnr=%s' % (r.get('ssim'), r.get('psnr')))}", file=sys.stderr)
        print("QUALITY BENCH FAIL", file=sys.stderr)
        sys.exit(1)
    print("QUALITY BENCH OK: JXL/AVIF/WebP/JPEG/PNG/HEVC-ref photos + AV1 presets film_archive/balanced/max_compression/custom (+ HEVC-ref video); thresholds passed")
finally:
    shutil.rmtree(tmp, ignore_errors=True)
PY
