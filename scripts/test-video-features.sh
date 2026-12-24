#!/usr/bin/env bash
# Host-проверка сохранения дополнений видео (шаг 16 плана):
# детекция HDR10/HLG/mastering/HDR10+/DV, 360/spherical, spatial audio,
# multi-audio, субтитров, глав, обложек; EffectivePlan-блокировки; post-probe ffprobe.
# Фикстуры генерируются в тестах host FFmpeg: HDR10 10-бит клип, MP4 с sv3d
# (equirectangular), 5.1 AAC, MKV с 2 аудио/субтитром/главой, MP4 с обложкой.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

FFMPEG="${SHRINK_FFMPEG:-$ROOT/native/host/bin/ffmpeg}"
FFPROBE="${SHRINK_FFPROBE:-$ROOT/native/host/bin/ffprobe}"
if [ ! -x "$FFMPEG" ] || [ ! -x "$FFPROBE" ]; then
  echo "test-video-features: нет host-инструментов ($FFMPEG / $FFPROBE); запустите native/scripts/build-host.sh" >&2
  exit 1
fi
encoders="$("$FFMPEG" -hide_banner -encoders 2>/dev/null || true)"
if ! grep -qw libsvtav1 <<<"$encoders"; then
  echo "test-video-features: в host ffmpeg нет энкодера libsvtav1" >&2
  exit 1
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-video-features.XXXXXX")"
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

# Unit: детекторы HDR/HLG/mastering/HDR10+/DV/spherical/spatial/multi-audio/субтитры/
# главы/обложка, FeaturePlan-политики, маппинг аргументов, post-probe проверка.
run_check "video feature detectors + plan/args unit" \
  -p shrink-video --lib

# Реальные host-фикстуры: HDR10 10-бит Preserve + 8-бит блокировка/Unsupported;
# 360 MP4 sv3d Preserve/Remove (и MKV Remove Unsupported); 5.1 spatial audio
# Preserve / Remove downmix / Copy Unsupported; multi-audio+субтитры+главы
# Preserve/Remove; обложка MP4 Preserve/Remove; HDR10+/DV политика.
run_check "feature_preservation: HDR10, 360, spatial audio, multi-audio/subs/chapters, cover, HDR10+/DV policy" \
  -p shrink-video -- --ignored feature_preservation

echo "VIDEO FEATURES OK: HDR10 (10-bit preserve / 8-bit block+tone-map Unsupported), 360 sv3d (MP4 preserve/remove; MKV remove Unsupported), spatial audio (copy preserve / reencode downmix), multi-audio+subtitles+chapters (preserve/remove), cover art (MP4 preserve/remove; MKV preserve Unsupported), HDR10+/DV (Preserve blocked, Remove plan allowed); post-probe ffprobe"
