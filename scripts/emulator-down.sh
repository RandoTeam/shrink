#!/usr/bin/env bash
# Выгружает ТОЛЬКО собственный эмулятор проекта по .runtime/project-emulator.json:
# `adb -s <serial> emu kill`, ожидание выхода записанного PID (при необходимости kill этого PID).
# Никогда не вызывает pkill/killall/adb kill-server и не трогает чужие AVD/процессы.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

STATE=".runtime/project-emulator.json"
WAIT_TIMEOUT="${EMULATOR_DOWN_TIMEOUT:-30}"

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

if [ ! -f "$STATE" ]; then
  echo "emulator-down: нет $STATE — нечего выгружать (no-op)"
  exit 0
fi

json_get() {
  local key=$1 file=$2
  sed -nE "s/.*\"${key}\"[[:space:]]*:[[:space:]]*(\"[^\"]*\"|[0-9]+).*/\1/p" "$file" | tail -n 1 | tr -d '"'
}
avd=$(json_get avd "$STATE")
serial=$(json_get serial "$STATE")
pid=$(json_get pid "$STATE")
echo "emulator-down: avd=${avd:-?} serial=${serial:-?} pid=${pid:-?}"

if [ -n "$serial" ] && command -v "$ADB" >/dev/null 2>&1; then
  "$ADB" -s "$serial" emu kill >/dev/null 2>&1 || true
fi

if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
  for _ in $(seq 1 "$WAIT_TIMEOUT"); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 1
  done
  if kill -0 "$pid" 2>/dev/null; then
    echo "emulator-down: pid $pid не завершился по emu kill, отправляю SIGTERM только этому PID"
    kill "$pid" 2>/dev/null || true
    for _ in $(seq 1 10); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  fi
  if kill -0 "$pid" 2>/dev/null; then
    echo "emulator-down: pid $pid всё ещё жив — оставляю без изменений, проверьте вручную" >&2
    exit 1
  fi
fi

rm -f "$STATE"
rmdir .runtime 2>/dev/null || true
echo "emulator-down: готово, state удалён"
