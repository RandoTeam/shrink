#!/usr/bin/env bash
# Host-проверка сохранения дополнений фото (шаг 13 плана):
# детекция (ICC/EXIF/XMP/GPS, Ultra HDR/ProXDR gain map, Motion Photo, анимации, альфа),
# сохранение/удаление по EffectivePlan и post-probe.
# Фикстуры генерируются в самих тестах через host FFmpeg + libultrahdr:
#   - Ultra HDR JPEG (base+gainmap+metadata) и JPEG→JPEG re-encode через libultrahdr;
#   - Motion Photo JPEG (XMP GCamera:MicroVideo + MP4 после EOI);
#   - анимации GIF/APNG/WebP и PNG с альфа-каналом.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "test-image-features: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-image-features.XXXXXX")"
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

# Детекторы (unit, без FFmpeg): EXIF/GPS-парсер, XMP-маркеры, JPEG EOI/MP4, PNG/WebP/GIF.
run_check "detectors: EXIF/GPS, XMP gainmap/motion, JPEG trailer, PNG/WebP/GIF" \
  -p shrink-image --lib features::

# libultrahdr: собрать реальный Ultra HDR JPEG, подтвердить is_uhdr_image,
# извлечь base/gainmap/metadata и пересобрать заново.
run_check "native UHDR: encode→is_uhdr_image→extract→rebuild (libultrahdr)" \
  -p shrink-native -- --ignored feature_preservation

# shrink-image интеграция: метаданные (Preserve/Remove/strip_gps/strip_metadata/ICC),
# Motion Photo JPEG (MP4 после EOI, блокировка WebP, Remove+strip), Ultra HDR JPEG→JPEG
# (libultrahdr + ресайз + post-probe, блокировка WebP, Unsupported AVIF, Remove gain map),
# анимации GIF/WebP/APNG (Preserve/Remove, блокировка JPEG, Unsupported AVIF),
# альфа PNG→WebP/JPEG (Preserve/блокировка/Remove).
run_check "preservation: metadata, Motion Photo, Ultra HDR, animations, alpha + post-probe" \
  -p shrink-image -- --ignored feature_preservation

echo "IMAGE FEATURES OK: metadata (ICC/EXIF/XMP/GPS), Ultra HDR/ProXDR gain map (JPEG/libultrahdr), Motion Photo (JPEG), animations (GIF/WebP/APNG), alpha; typed FeatureBlocked/Unsupported; post-probe подтверждает"
