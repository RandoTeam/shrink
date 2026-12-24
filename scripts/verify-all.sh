#!/usr/bin/env bash
# Полная многоуровневая приёмка Shrink (шаги 49/50): Rust fmt/clippy/tests, host-матрицы,
# Android-ядро, Gradle unit/Roborazzi/lint/assemble, instrumented E2E на AVD shrink_api37,
# release-check (при заданных SHRINK_RELEASE_*), иконка Blender, документация и гигиена.
# Trap на EXIT/INT/TERM выгружает собственный эмулятор, останавливает Gradle daemon
# и пишет build/verification-report/status.txt (PASS/FAIL).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

REPORT="build/verification-report"
LOGS="$REPORT/logs"
STATUS="$REPORT/status.txt"
SUMMARY="$REPORT/summary.txt"
mkdir -p "$REPORT"
rm -rf "$LOGS"
mkdir -p "$LOGS"
: > "$SUMMARY"
: > "$STATUS"
SUCCESS=0

log() { echo "$(date -Iseconds) $*" | tee -a "$SUMMARY"; }

cleanup() {
  local rc=$?
  if [ "$SUCCESS" -ne 1 ] || [ "$rc" -ne 0 ]; then
    echo "FAIL" > "$STATUS"
  fi
  bash scripts/emulator-down.sh >/dev/null 2>&1 || true
  ./gradlew --stop >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 130' INT TERM

run() {
  local name="$1"; shift
  log "START $name: $*"
  local rc=0
  "$@" > "$LOGS/$name.log" 2>&1 || rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "FAIL" > "$STATUS"
    log "FAIL $name (rc=$rc, log=$LOGS/$name.log)"
    tail -n 35 "$LOGS/$name.log" >&2 || true
    exit "$rc"
  fi
  log "OK $name"
}

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1; fi
}
SDK="$(sdk_dir)"
ADB="${ADB:-$(command -v adb 2>/dev/null || true)}"
if [ -z "$ADB" ] && [ -n "$SDK" ] && [ -x "$SDK/platform-tools/adb" ]; then ADB="$SDK/platform-tools/adb"; fi
ADB="${ADB:-adb}"

own_serial() {
  if [ -f .runtime/project-emulator.json ]; then
    sed -nE 's/.*"serial"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/p' .runtime/project-emulator.json | tail -n 1
  fi
}

uninstall_test_packages() {
  local s
  s="$(own_serial)"
  [ -n "$s" ] || return 0
  timeout 15 "$ADB" -s "$s" uninstall dev.randoteam.shrink >/dev/null 2>&1 || true
  timeout 15 "$ADB" -s "$s" uninstall dev.randoteam.shrink.test >/dev/null 2>&1 || true
  return 0
}

icon_check() {
  blender --background --python-exit-code 1 --python design/icon/build_icon.py && python3 design/icon/verify.py
}

release_build() {
  ./gradlew :app:lintRelease :app:assembleRelease :app:bundleRelease
}

release_device_smoke() {
  local s apk
  s="$(own_serial)"
  apk="app/build/outputs/apk/release/app-release.apk"
  [ -n "$s" ] || { echo "release smoke: нет собственного эмулятора"; return 1; }
  [ -s "$apk" ] || { echo "release smoke: нет $apk"; return 1; }
  timeout 20 "$ADB" -s "$s" uninstall dev.randoteam.shrink >/dev/null 2>&1 || true
  timeout 30 "$ADB" -s "$s" install "$apk" >/dev/null
  timeout 10 "$ADB" -s "$s" logcat -c
  timeout 10 "$ADB" -s "$s" shell am start -n dev.randoteam.shrink/.MainActivity >/dev/null
  sleep 3
  timeout 10 "$ADB" -s "$s" shell dumpsys activity activities | grep -q 'topResumedActivity=.*dev.randoteam.shrink/.MainActivity' || {
    echo "release smoke: MainActivity не на переднем плане"; return 1; }
  if timeout 10 "$ADB" -s "$s" logcat -d -b crash | grep -q 'FATAL EXCEPTION'; then
    timeout 10 "$ADB" -s "$s" logcat -d -b crash | tail -30
    return 1
  fi
  timeout 20 "$ADB" -s "$s" uninstall dev.randoteam.shrink >/dev/null 2>&1 || true
  return 0
}

log "verify-all: старт $(date -Iseconds)"

# 1) Rust-ядро: fmt, clippy -D warnings, unit + FFI ignored (реальные runner/fixtures).
run rust-verify bash scripts/verify-rust.sh
run rust-ffi-probe cargo test --manifest-path core/Cargo.toml -p shrink-ffi --lib probe_features_real_fixtures -- --ignored
run rust-ffi-runner cargo test --manifest-path core/Cargo.toml -p shrink-ffi --lib -- --ignored real_runner
run validate-skill bash scripts/validate-skill.sh

# 2) Host-кодеки/качество/калибровка/матрицы.
run quality-bench bash scripts/quality-bench.sh
run calibrate-estimate bash scripts/calibrate-estimate.sh
run image-matrix bash scripts/test-image-matrix.sh
run image-features bash scripts/test-image-features.sh
run video-matrix bash scripts/test-video-matrix.sh
run video-features bash scripts/test-video-features.sh

# 3) Android-ядро и статические проверки/иконка/документы.
run android-core bash scripts/build-android-core.sh
run check-16kb bash scripts/check-16kb.sh
run check-permissions bash scripts/check-permissions.sh
run check-localization bash scripts/check-localization.sh
run check-docs bash scripts/check-docs.sh
run icon-blender icon_check

# 4) Gradle: debug lint/assemble/unit/Roborazzi.
run gradle-debug ./gradlew :app:lintDebug :app:assembleDebug :app:testDebugUnitTest :app:verifyRoborazziDebug

# 5) Release lint/build/check (нужна внешняя подпись SHRINK_RELEASE_*).
if [ -n "${SHRINK_RELEASE_STORE_FILE:-}" ]; then
  run gradle-release release_build
  run release-check bash scripts/check-release.sh
else
  log "SKIP gradle-release/release-check: SHRINK_RELEASE_* не заданы (unsigned release не проверяется check-release.sh)"
  run gradle-lint-release ./gradlew :app:lintRelease
fi

# 6) Эмулятор API 37: instrumented E2E и release install/launch smoke.
run emulator-up bash scripts/emulator-up.sh
run uninstall-old uninstall_test_packages
run connected-debug ./gradlew :app:connectedDebugAndroidTest
if [ -n "${SHRINK_RELEASE_STORE_FILE:-}" ] && [ -s app/build/outputs/apk/release/app-release.apk ]; then
  run release-device-smoke release_device_smoke
  run release-ui bash scripts/verify-release-ui.sh
fi

# 7) Выгрузка собственного эмулятора и проверка гигиены ресурсов.
run emulator-down bash scripts/emulator-down.sh
run check-resources bash scripts/check-resources.sh --expect-none

echo PASS > "$STATUS"
SUCCESS=1
log "verify-all: PASS $(date -Iseconds) (logs: $LOGS)"
