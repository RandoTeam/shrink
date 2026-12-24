#!/usr/bin/env bash
# Замер мощности/SoC на реальном устройстве (шаг 22 плана).
# Без подключённого Android-устройства честно пишет SKIPPED и не имитирует замеры.
# На реальном Snapdragon 8 Gen 3/Elite (после шагов 39.1/41) сюда добавить прогон
# 5 ступеней мощности × пресеты через device-side E2E/бенчмарк приложения;
# сейчас скрипт собирает только свойства устройства и фиксирует статус.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
OUT="build/device-benchmark"
mkdir -p "$OUT"

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1; fi
}
SDK="$(sdk_dir)"
ADB="${ADB:-$(command -v adb 2>/dev/null || true)}"
if [ -z "$ADB" ] && [ -n "$SDK" ] && [ -x "$SDK/platform-tools/adb" ]; then ADB="$SDK/platform-tools/adb"; fi
if [ -z "$ADB" ] || [ ! -x "$ADB" ]; then
  echo "SKIPPED: нет adb — замер на реальном устройстве не выполнен" | tee "$OUT/status.txt"
  exit 0
fi

serial="$(timeout 5 "$ADB" devices 2>/dev/null | awk 'NR > 1 && $2 == "device" { print $1; exit }' || true)"
if [ -z "$serial" ]; then
  echo "SKIPPED: нет подключённого Android-устройства — замер на реальном устройстве не выполнен (см. docs/device-checklist.md)" | tee "$OUT/status.txt"
  exit 0
fi

{
  echo "serial=$serial"
  echo "model=$(timeout 5 "$ADB" -s "$serial" shell getprop ro.product.model 2>/dev/null | tr -d '\r')"
  echo "soc_model=$(timeout 5 "$ADB" -s "$serial" shell getprop ro.soc.model 2>/dev/null | tr -d '\r')"
  echo "board=$(timeout 5 "$ADB" -s "$serial" shell getprop ro.product.board 2>/dev/null | tr -d '\r')"
  echo "hardware=$(timeout 5 "$ADB" -s "$serial" shell getprop ro.hardware 2>/dev/null | tr -d '\r')"
  echo "build=$(timeout 5 "$ADB" -s "$serial" shell getprop ro.build.version.release 2>/dev/null | tr -d '\r')/$(timeout 5 "$ADB" -s "$serial" shell getprop ro.build.version.sdk 2>/dev/null | tr -d '\r')"
  timeout 5 "$ADB" -s "$serial" shell dumpsys battery 2>/dev/null | grep -E 'temperature|status|level' | tr -d '\r' || true
} > "$OUT/device.txt"
echo "SKIPPED: device-side encode benchmark (5 ступеней мощности × пресеты, температура/время/размер) выполняется на реальном устройстве после E2E шага 41; свойства устройства сохранены в $OUT/device.txt" | tee "$OUT/status.txt"
