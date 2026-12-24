#!/usr/bin/env bash
# Host-матрица фото-конвейера (шаг 12 плана): проверяет реальное кодирование
# host-FFmpeg по тем же кодекам/аргументам, что использует shrink-image, и
# подтверждает результат через ffprobe. HEIC-кодирование должно быть Unsupported
# (проверяется unit-тестом shrink-image). Запускает только host-инструменты.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "test-image-matrix: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-image-matrix.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

# Фикстура: 640x480 PNG с деталями и шумом (как в shrink-image::matrix).
"$FFMPEG" -hide_banner -loglevel error -y -f lavfi \
  -i "testsrc2=size=640x480:rate=1,noise=alls=12:allf=t+u" \
  -frames:v 1 "$TMP/source.png"
[ -s "$TMP/source.png" ] || { echo "FAIL: фикстура не создана" >&2; exit 1; }

probe_field() {
  "$FFPROBE" -v error -select_streams v:0 -show_entries "stream=$1" -of default=nw=1:nk=1 "$2" | head -n 1 | tr -d '\r'
}

fail=0
check_case() {
  local name=$1 file=$2 want_codec=$3 want_w=$4 want_h=$5
  if [ ! -s "$file" ]; then
    echo "FAIL $name: файл не создан: $file" >&2
    fail=1
    return
  fi
  local codec w h size
  codec="$(probe_field codec_name "$file")"
  w="$(probe_field width "$file")"
  h="$(probe_field height "$file")"
  size="$(stat -c%s "$file")"
  if [ "$codec" != "$want_codec" ] || [ "$w" != "$want_w" ] || [ "$h" != "$want_h" ]; then
    echo "FAIL $name: codec=$codec size=${w}x${h} (ожидалось $want_codec ${want_w}x${want_h})" >&2
    fail=1
  else
    echo "OK $name: codec=$codec ${w}x${h}, ${size} Б"
  fi
}

encode() {
  local out=$1; shift
  "$FFMPEG" -hide_banner -loglevel error -y -i "$TMP/source.png" "$@" "$out"
}

# Аргументы соответствуют shrink-image::build_photo_args (PhotoSettings, quality=90, effort=7).
encode "$TMP/out.jxl" -c:v libjxl -effort 7 -distance 1.00 -threads 2 -map_metadata 0
check_case "JXL (libjxl, distance 1.00)" "$TMP/out.jxl" jpegxl 640 480

encode "$TMP/out.avif" -c:v libaom-av1 -crf 30 -b:v 0 -cpu-used 6 -row-mt 1 -pix_fmt yuv420p -frames:v 1 -f avif
check_case "AVIF (libaom-av1 + avif muxer)" "$TMP/out.avif" av1 640 480

encode "$TMP/out.webp" -c:v libwebp -quality 90 -lossless 0 -compression_level 4 -threads 2
check_case "WebP (libwebp, quality 90)" "$TMP/out.webp" webp 640 480

encode "$TMP/out.jpg" -c:v mjpeg -q:v 5 -pix_fmt yuvj420p
check_case "JPEG (mjpeg, q 5)" "$TMP/out.jpg" mjpeg 640 480

encode "$TMP/out.png" -c:v png -compression_level 7
check_case "PNG (png, compression 7)" "$TMP/out.png" png 640 480

encode "$TMP/out.gif" -c:v gif
check_case "GIF (gif)" "$TMP/out.gif" gif 640 480

encode "$TMP/out.bmp" -c:v bmp
check_case "BMP (bmp)" "$TMP/out.bmp" bmp 640 480

encode "$TMP/out.tiff" -c:v tiff
check_case "TIFF (tiff)" "$TMP/out.tiff" tiff 640 480

encode "$TMP/out_resized.webp" -vf "scale=320:-1:flags=lanczos" -c:v libwebp -quality 85 -lossless 0
check_case "Resize 320x240 (Lanczos) -> WebP" "$TMP/out_resized.webp" webp 320 240

# HEIC-кодирование в текущей сборке обязано быть Unsupported (типизированная ошибка).
if ! (cd core && cargo test -q -p shrink-image --lib rejects_invalid_settings_and_heic >/dev/null 2>&1); then
  echo "FAIL HEIC: shrink-image не вернул типизированный Unsupported для HEIC-кодирования" >&2
  fail=1
else
  echo "OK HEIC: кодирование честно возвращает Unsupported"
fi

# Нативные decode/probe (шаг 12.2): AVIF→PAM через libheif(AOM), JPEG Ultra-HDR probe (libultrahdr),
# типизированные ошибки на битых HEIC/RAW и лимит пикселей.
if ! (cd core && cargo test -q -p shrink-native -- --ignored native_decode >/dev/null 2>&1); then
  echo "FAIL native_decode: shrink-native probe/decode AVIF/JPEG/ошибки" >&2
  fail=1
else
  echo "OK native decode/probe: AVIF→PAM (libheif+AOM, PAM читается FFmpeg), JPEG Ultra-HDR probe, typed errors/limits"
fi
if [ -n "${SHRINK_HEIC_FIXTURE:-}" ] || [ -n "${SHRINK_RAW_FIXTURE:-}" ]; then
  if ! (cd core && cargo test -q -p shrink-native -- --ignored native_decode_fixture_env >/dev/null 2>&1); then
    echo "FAIL real fixtures: декодирование HEIC/RAW из SHRINK_HEIC_FIXTURE/SHRINK_RAW_FIXTURE" >&2
    fail=1
  else
    echo "OK real fixtures: HEIC/RAW decode (probe+decode→PAM)"
  fi
else
  echo "SKIPPED (manual): реальные HEIC/RAW фикстуры не заданы (SHRINK_HEIC_FIXTURE / SHRINK_RAW_FIXTURE)"
fi
# Интеграция shrink-image: AVIF-вход → WebP через FFmpeg-путь; битый HEIC → типизированная ошибка.
if ! (cd core && cargo test -q -p shrink-image -- --ignored native_decode >/dev/null 2>&1); then
  echo "FAIL shrink-image native_decode: AVIF→WebP или типизированная ошибка HEIC" >&2
  fail=1
else
  echo "OK shrink-image native_decode: AVIF→WebP (FFmpeg), invalid HEIC → typed error"
fi

if [ "$fail" -ne 0 ]; then
  echo "IMAGE MATRIX FAIL" >&2
  exit 1
fi
echo "IMAGE MATRIX OK: JXL, AVIF, WebP, JPEG, PNG, GIF, BMP, TIFF, resize; HEIC=Unsupported; native decode/probe (AVIF→PAM, ошибки/лимиты); real HEIC/RAW fixtures: manual unless env set"
