#!/usr/bin/env bash
# Host-инструменты для тестов/CLI. На хосте используется системный FFmpeg 8.1.2
# (Ubuntu) с проверкой наличия нужных кодеков/фильтров; для Android те же
# функции собираются из закреплённых исходников скриптом build-android.sh.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HOST="$ROOT/native/host/bin"
mkdir -p "$HOST"

FFMPEG_BIN="${FFMPEG_BIN:-$(command -v ffmpeg || true)}"
FFPROBE_BIN="${FFPROBE_BIN:-$(command -v ffprobe || true)}"
[ -n "$FFMPEG_BIN" ] || { echo "ffmpeg не найден в PATH" >&2; exit 1; }
[ -n "$FFPROBE_BIN" ] || { echo "ffprobe не найден в PATH" >&2; exit 1; }

ln -sf "$FFMPEG_BIN" "$HOST/ffmpeg"
ln -sf "$FFPROBE_BIN" "$HOST/ffprobe"

echo "[host] $("$HOST/ffmpeg" -version | head -1)"
ENCODERS="$("$HOST/ffmpeg" -hide_banner -encoders 2>/dev/null || true)"
for enc in libsvtav1 libaom-av1 libopus libjxl libwebp; do
  if ! rg -qw "$enc" <<<"$ENCODERS"; then
    echo "В системном ffmpeg нет энкодера $enc" >&2
    exit 1
  fi
done
DECODERS="$("$HOST/ffmpeg" -hide_banner -decoders 2>/dev/null || true)"
if ! rg -qw 'av1' <<<"$DECODERS"; then
  echo "В системном ffmpeg нет AV1-декодера" >&2
  exit 1
fi
FILTERS="$("$HOST/ffmpeg" -hide_banner -filters 2>/dev/null || true)"
for f in noise unsharp deband nlmeans; do
  if ! rg -qw "$f" <<<"$FILTERS"; then
    echo "В системном ffmpeg нет фильтра $f" >&2
    exit 1
  fi
done
echo "[host] кодеки и фильтры проверены: libsvtav1, libaom-av1, libopus, libjxl, libwebp, av1, noise/unsharp/deband/nlmeans"
