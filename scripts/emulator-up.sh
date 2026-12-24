#!/usr/bin/env bash
# Поднимает только AVD проекта `shrink_api37` (headless) и записывает
# {avd, serial, pid, started_at} в .runtime/project-emulator.json.
# Чужие эмуляторы/AVD не трогает; при сбое чистит только запущенный им процесс.
# Все adb-вызовы ограничены timeout, общий цикл — дедлайном (не зависает на offline-устройстве).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

AVD=shrink_api37
STATE=".runtime/project-emulator.json"
LOG=".runtime/emulator-up.log"
BOOT_TIMEOUT="${EMULATOR_BOOT_TIMEOUT:-300}"
ADB_TIMEOUT="${EMULATOR_ADB_TIMEOUT:-5}"
mkdir -p .runtime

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
EMULATOR="${EMULATOR:-$(command -v emulator 2>/dev/null || true)}"
if [ -z "$EMULATOR" ] && [ -n "$SDK" ] && [ -x "$SDK/emulator/emulator" ]; then EMULATOR="$SDK/emulator/emulator"; fi
[ -n "$ADB" ] && [ -x "$ADB" ] || { echo "emulator-up: не найден adb (задайте ADB=...)" >&2; exit 1; }
[ -n "$EMULATOR" ] && [ -x "$EMULATOR" ] || { echo "emulator-up: не найден emulator (задайте EMULATOR=...)" >&2; exit 1; }

adb_t() { timeout "$ADB_TIMEOUT" "$ADB" "$@"; }

json_get() {
  local key=$1 file=$2
  sed -nE "s/.*\"${key}\"[[:space:]]*:[[:space:]]*(\"[^\"]*\"|[0-9]+).*/\1/p" "$file" | tail -n 1 | tr -d '"'
}

is_booted() {
  local serial=$1
  [ "$(adb_t -s "$serial" get-state 2>/dev/null | tr -d '\r' || true)" = "device" ] || return 1
  [ "$(adb_t -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)" = "1" ]
}

# Уже запущен наш эмулятор по state-файлу?
if [ -f "$STATE" ]; then
  old_serial=$(json_get serial "$STATE")
  old_pid=$(json_get pid "$STATE")
  if [ -n "$old_pid" ] && kill -0 "$old_pid" 2>/dev/null && [ -n "$old_serial" ] && \
     ps -eo pid=,args= | awk -v p="$old_pid" '$1 == p && /qemu-system/ && /-avd shrink_api37/ { found=1 } END { exit(found ? 0 : 1) }'; then
    deadline=$((SECONDS + BOOT_TIMEOUT))
    while [ "$SECONDS" -lt "$deadline" ]; do
      if is_booted "$old_serial"; then
        echo "emulator-up: уже запущен avd=$AVD serial=$old_serial pid=$old_pid (boot completed)"
        exit 0
      fi
      kill -0 "$old_pid" 2>/dev/null || break
      sleep 2
    done
    if is_booted "$old_serial"; then
      echo "emulator-up: уже запущен avd=$AVD serial=$old_serial pid=$old_pid (boot completed)"
      exit 0
    fi
    echo "emulator-up: state указывает на запущенный pid=$old_pid, но устройство не готово; state оставлен, выгрузите через emulator-down.sh" >&2
    exit 1
  fi
  echo "emulator-up: удаляю устаревший state ($STATE)"
  rm -f "$STATE"
fi

if ! "$EMULATOR" -list-avds | grep -qx "$AVD"; then
  echo "emulator-up: AVD '$AVD' не найден (доступные: $("$EMULATOR" -list-avds | tr '\n' ' '))" >&2
  exit 1
fi

# Учитываем только уже онлайн-устройства, чтобы offline-хвост от прошлого запуска не мешал.
before_online=$(adb_t devices 2>/dev/null | awk 'NR > 1 && $1 ~ /^emulator-/ && $2 == "device" { print $1 }' | sort || true)
"$EMULATOR" -avd "$AVD" -no-window -no-audio -no-boot-anim -no-snapshot-save -gpu swiftshader_indirect >"$LOG" 2>&1 &
pid=$!

cleanup_failed() {
  if [ -n "${serial:-}" ]; then adb_t -s "$serial" emu kill >/dev/null 2>&1 || true; fi
  if kill -0 "$pid" 2>/dev/null; then
    kill "$pid" 2>/dev/null || true
    for _ in $(seq 1 10); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    if kill -0 "$pid" 2>/dev/null; then kill -9 "$pid" 2>/dev/null || true; fi
  fi
  rm -f "$STATE"
}

serial=""
deadline=$((SECONDS + BOOT_TIMEOUT))
while [ "$SECONDS" -lt "$deadline" ]; do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "emulator-up: процесс эмулятора завершился при старте (см. $LOG)" >&2
    tail -n 15 "$LOG" >&2 || true
    cleanup_failed
    exit 1
  fi
  now_online=$(adb_t devices 2>/dev/null | awk 'NR > 1 && $1 ~ /^emulator-/ && $2 == "device" { print $1 }' | sort || true)
  for candidate in $(comm -13 <(printf '%s\n' "$before_online") <(printf '%s\n' "$now_online") | tr '\n' ' ' || true); do
    name=$(adb_t -s "$candidate" emu avd name 2>/dev/null | head -n 1 | tr -d '\r' || true)
    if [ "$name" = "$AVD" ]; then serial="$candidate"; break; fi
  done
  if [ -n "$serial" ]; then break; fi
  sleep 2
done
if [ -z "$serial" ]; then
  echo "emulator-up: новый эмулятор AVD '$AVD' не появился онлайн в adb devices за ${BOOT_TIMEOUT}s" >&2
  tail -n 15 "$LOG" >&2 || true
  cleanup_failed
  exit 1
fi

booted=0
deadline=$((SECONDS + BOOT_TIMEOUT))
while [ "$SECONDS" -lt "$deadline" ]; do
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "emulator-up: процесс эмулятора завершился во время загрузки (serial=$serial)" >&2
    tail -n 15 "$LOG" >&2 || true
    cleanup_failed
    exit 1
  fi
  if is_booted "$serial"; then booted=1; break; fi
  sleep 2
done
if [ "$booted" -ne 1 ]; then
  echo "emulator-up: устройство $serial не загрузилось за ${BOOT_TIMEOUT}s" >&2
  tail -n 15 "$LOG" >&2 || true
  cleanup_failed
  exit 1
fi

avd_name=$(adb_t -s "$serial" emu avd name 2>/dev/null | head -n 1 | tr -d '\r' || true)
if [ -n "$avd_name" ] && [ "$avd_name" != "$AVD" ]; then
  echo "emulator-up: новый serial $serial принадлежит AVD '$avd_name', а не '$AVD' — не трогаю, выхожу" >&2
  cleanup_failed
  exit 1
fi

started_at=$(date -Iseconds)
printf '{"avd":"%s","serial":"%s","pid":%s,"started_at":"%s"}\n' "$AVD" "$serial" "$pid" "$started_at" > "$STATE"
echo "emulator-up: avd=$AVD serial=$serial pid=$pid boot_completed=1 state=$STATE"
