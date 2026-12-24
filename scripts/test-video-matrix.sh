#!/usr/bin/env bash
# Host-матрица видео-конвейера AV1 (шаг 15 плана):
# unit-аргументы/прогресс/верификация + реальные host-конвертации с фикстурами
# sharp/grain/animation/dark и пост-проверкой через ffprobe (av1, pix_fmt,
# разрешение, кадры, длительность, аудио copy/Opus/AAC, много дорожек,
# субтитры, главы, цветовые теги, контейнеры MP4/MKV/WebM).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "test-video-matrix: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi

encoders="$("$FFMPEG" -hide_banner -encoders 2>/dev/null || true)"
filters="$("$FFMPEG" -hide_banner -filters 2>/dev/null || true)"
for enc in libsvtav1 libaom-av1 libopus; do
  if ! grep -qw "$enc" <<<"$encoders"; then
    echo "test-video-matrix: в host ffmpeg нет энкодера $enc" >&2
    exit 1
  fi
done
for filter in nlmeans unsharp deband; do
  if ! grep -qw "$filter" <<<"$filters"; then
    echo "test-video-matrix: в host ffmpeg нет фильтра $filter" >&2
    exit 1
  fi
done

TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-video-matrix.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

run_check() {
  local name=$1; shift
  local log="$TMP/check.log"
  if ! (cd core && cargo test -q "$@" >"$log" 2>&1); then
    echo "FAIL $name:" >&2
    cat "$log" >&2
    exit 1
  fi
  local summary
  summary="$(grep -E '^test result:' "$log" | tr '\n' ' ' | sed 's/[[:space:]]*$//')"
  echo "OK $name${summary:+ [$summary]}"
}

# Unit: сборка аргументов (SVT/libaom, фильтры, зерно, 10-бит, аудио, resize),
# прогресс-парсер, чистая проверка пост-probe (кодек/pix_fmt/разрешение/длительность/аудио/главы/цвет).
run_check "unit args/filters/progress/verify-post-probe" \
  -p shrink-video --lib

# Реальные фикстуры sharp/grain/animation/dark + resize/color tags + multi-track
# (2 аудио, субтитры, главы) → AV1 с проверкой ffprobe внутри convert_video и теста.
run_check "matrix fixtures: sharp, grain, animation, dark, resize/color, multi-track/subtitles/chapters" \
  -p shrink-video -- --ignored matrix_

# Остальные host-проверки движка: film archive 10-бит, libaom fallback, SoC-tuning,
# реальная пауза/возобновление процесса, отмена.
run_check "engine: film archive, libaom fallback, SoC, pause/resume, cancel" \
  -p shrink-video -- --ignored --skip matrix_ --skip feature_preservation

echo "VIDEO MATRIX OK: AV1 SVT-AV1/libaom, 8/10-bit (yuv420p/yuv420p10le), MP4/MKV/WebM, audio copy/Opus/AAC, multi-audio, subtitles (subrip/mov_text), chapters, resize/color-range/colorspace, post-probe ffprobe (codec/frames/duration/audio/container); fixtures sharp/grain/animation/dark"
