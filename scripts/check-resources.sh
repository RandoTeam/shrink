#!/usr/bin/env bash
# Гигиена ресурсов ПК: проверяет, не остались ли запущенными СОБСТВЕННЫЕ эмулятор проекта
# (AVD shrink_api37) и проектный Blender (build_icon.py / shrink_icon). Чужие процессы
# только показывает (не трогает). С `--expect-none` возвращает 0 только если своих нет.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

EXPECT_NONE=0
case "${1:-}" in
  "") ;;
  --expect-none) EXPECT_NONE=1 ;;
  *) echo "использование: bash scripts/check-resources.sh [--expect-none]" >&2; exit 2 ;;
esac

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then
    sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1
  fi
}
SDK="$(sdk_dir)"
ADB="${ADB:-$(command -v adb 2>/dev/null || true)}"
if [ -z "$ADB" ] && [ -n "$SDK" ] && [ -x "$SDK/platform-tools/adb" ]; then ADB="$SDK/platform-tools/adb"; fi
ADB="${ADB:-adb}"

ps_lines() {
  ps -eo pid=,args= 2>/dev/null | awk -v me="$$" '$1 != me'
}

own_emulator=$(ps_lines | awk '/qemu-system/ && /-avd shrink_api37/ && !/awk/ { print }')
own_blender=$(ps_lines | awk '/(^|[ \/])blender([ ]|$)/ && /(build_icon\.py|shrink_icon)/ && !/awk/ { print }')
foreign_emulator=$(ps_lines | awk '/qemu-system/ && !/-avd shrink_api37/ && !/awk/ { print }')
foreign_blender=$(ps_lines | awk '/(^|[ \/])blender([ ]|$)/ && !/(build_icon\.py|shrink_icon)/ && !/awk/ { print }')

# Дополнительно опрашиваем adb: вдруг AVD shrink_api37 виден под другим процессом/именем.
own_adb_serials=""
if command -v "$ADB" >/dev/null 2>&1; then
  for s in $("$ADB" devices 2>/dev/null | awk 'NR > 1 && $1 ~ /^emulator-/ { print $1 }'); do
    name=$(timeout 3 "$ADB" -s "$s" emu avd name 2>/dev/null | head -n 1 | tr -d '\r' || true)
    if [ "$name" = "shrink_api37" ]; then own_adb_serials="$own_adb_serials $s"; fi
  done
fi

state_present=0
if [ -f .runtime/project-emulator.json ]; then
  state_present=1
  echo "state-файл: .runtime/project-emulator.json ($(tr -d '\n' < .runtime/project-emulator.json))"
fi

if [ -n "$own_emulator" ]; then
  echo "СВОЙ эмулятор проекта (AVD shrink_api37):"
  printf '%s\n' "$own_emulator"
fi
if [ -n "$own_adb_serials" ]; then
  echo "Свой AVD виден в adb devices:$own_adb_serials"
fi
if [ -n "$own_blender" ]; then
  echo "СВОЙ проектный Blender:"
  printf '%s\n' "$own_blender"
fi

if [ -z "$own_emulator" ] && [ -z "$own_adb_serials" ] && [ -z "$own_blender" ]; then
  echo "Собственных эмулятора shrink_api37 и Blender нет."
fi

echo "--- Посторонние эмуляторы (не трогаем):"
if [ -n "$foreign_emulator" ]; then printf '%s\n' "$foreign_emulator"; else echo "нет"; fi
echo "--- Посторонний Blender (не трогаем):"
if [ -n "$foreign_blender" ]; then printf '%s\n' "$foreign_blender"; else echo "нет"; fi

if [ "$EXPECT_NONE" -eq 1 ]; then
  if [ -n "$own_emulator" ] || [ -n "$own_adb_serials" ] || [ -n "$own_blender" ] || [ "$state_present" -eq 1 ]; then
    echo "RESOURCES FAIL: собственные ресурсы проекта ещё запущены/не выгружены (выгрузите: bash scripts/emulator-down.sh)" >&2
    exit 1
  fi
  echo "RESOURCES OK: собственных ресурсов проекта не осталось"
fi
exit 0
