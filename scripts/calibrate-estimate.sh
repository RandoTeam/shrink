#!/usr/bin/env bash
# Host-калибровка прогноза размера Shrink (шаг 18 плана):
# запускает игнорируемый тест `shrink-estimate` `estimate_calibration_corpus_produces_report`,
# который генерирует синтетический корпус (фото: sharp/noise/large/16-bit HDR;
# видео: sharp/grain/animation/dark + target-bitrate с аудио), делает реальные
# пробные кодирования через `shrink-image::convert_photo` и
# `shrink-video::convert_video`, подбирает поправочные коэффициенты `Calibration`
# (множители фото по кодекам + наблюдаемый диапазон, поправки `crf:N`) и пишет
# `target/estimate-calibration.json`. Затем проверяет JSON и допуски:
# фото — медиана ≤20% или 100% замеров в честном диапазоне `low..high`;
# CRF-видео — медиана ≤25% и ≥80% в ±35%; target-bitrate формула — ±3%,
# фактические single-pass отклонения AV1 фиксируются информационно.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "calibrate-estimate: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi
export SHRINK_FFMPEG="$FFMPEG"
export SHRINK_FFPROBE="$FFPROBE"
REPORT="$ROOT/target/estimate-calibration.json"
(cd "$ROOT/core" && cargo test -p shrink-estimate -- --ignored --nocapture)
if [ ! -s "$REPORT" ]; then
  echo "calibrate-estimate: отчёт не создан: $REPORT" >&2
  exit 1
fi
python3 - "$REPORT" <<'PY'
import json
import sys
from pathlib import Path

path = Path(sys.argv[1])
data = json.loads(path.read_text(encoding="utf-8"))
metrics = data["metrics"]
calibration = data["calibration"]
problems = []
if not metrics.get("passed"):
    problems.append("metrics.passed == false")
if metrics.get("photo_samples", 0) < 20:
    problems.append(f"photo_samples={metrics.get('photo_samples')} < 20 (4 кейса × 5 пресетов)")
if metrics.get("video_crf_samples", 0) < 16:
    problems.append(f"video_crf_samples={metrics.get('video_crf_samples')} < 16 (4 кейса × 4 пресета)")
if metrics.get("video_target_samples", 0) < 1:
    problems.append("нет замера target-bitrate")
if not metrics.get("video_target_formula_math_within_3_percent"):
    problems.append("математическая формула target-bitrate вне ±3%")
photo_ok = (
    metrics.get("photo_median_abs_error", 1.0) <= 0.20
    or metrics.get("photo_within_range_ratio", 0.0) >= 1.0
)
if not photo_ok:
    problems.append("фото: ни медиана ≤20%, ни 100% в honest range")
if metrics.get("video_crf_median_abs_error", 1.0) > 0.25:
    problems.append("CRF-видео медиана > 25%")
if metrics.get("video_crf_within_35_percent_ratio", 0.0) < 0.80:
    problems.append("CRF-видео в ±35% < 80%")
if not calibration.get("photo_codec_multipliers"):
    problems.append("нет таблицы photo_codec_multipliers")
if not calibration.get("video_corrections"):
    problems.append("нет таблицы video_corrections")
if problems:
    print("CALIBRATION FAILED:\n - " + "\n - ".join(problems), file=sys.stderr)
    raise SystemExit(1)
print(
    "CALIBRATION OK: "
    f"photo median={metrics['photo_median_abs_error']:.3f} "
    f"within20={metrics['photo_within_20_percent_ratio']:.2f} "
    f"honest_range={metrics['photo_within_range_ratio']:.2f}; "
    f"video CRF median={metrics['video_crf_median_abs_error']:.3f} "
    f"within35={metrics['video_crf_within_35_percent_ratio']:.2f}; "
    f"target formula ±3%={metrics['video_target_formula_math_within_3_percent']} "
    f"actual_single_pass_dev={metrics['video_target_actual_median_abs_error']:.3f}"
)
print(f"report: {path} ({path.stat().st_size} bytes)")
PY
# Приложение использует откалиброванные таблицы из asset; обновляем его вместе с артефактом,
# чтобы сборка APK не отставала от свежей калибровки (G5.3).
ASSET_DIR="$ROOT/app/src/main/assets"
mkdir -p "$ASSET_DIR"
cp "$REPORT" "$ASSET_DIR/estimate-calibration.json"
echo "asset: $ASSET_DIR/estimate-calibration.json"
