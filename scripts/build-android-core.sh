#!/usr/bin/env bash
# Сборка Rust-ядра под Android (UniFFI cdylib) и генерация Kotlin-биндингов.
# Результат:
#   app/src/main/jniLibs/<abi>/libshrink_ffi.so  (ABI: arm64-v8a, x86_64)
#   app/src/main/java/dev/randoteam/shrink/core/shrink_ffi.kt
# Требует: Rust targets aarch64-linux-android/x86_64-linux-android, cargo-ndk, Android NDK 29.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then
    sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1
  fi
}
SDK="$(sdk_dir)"
NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK" ] && [ -n "$SDK" ]; then
  if [ -d "$SDK/ndk/29.0.14206865" ]; then
    NDK="$SDK/ndk/29.0.14206865"
  else
    NDK="$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n 1 || true)"
  fi
fi
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
  echo "build-android-core: не найден Android NDK (задайте ANDROID_NDK_HOME)" >&2
  exit 1
fi
if [ -n "$SDK" ]; then export ANDROID_HOME="${ANDROID_HOME:-$SDK}"; fi
export ANDROID_NDK_HOME="$NDK"
API="${ANDROID_API:-34}"
ABIS="${ABIS:-arm64-v8a x86_64}"
command -v cargo >/dev/null 2>&1 || { echo "build-android-core: нет cargo" >&2; exit 1; }
cargo ndk --help >/dev/null 2>&1 || { echo "build-android-core: нет cargo-ndk (cargo install cargo-ndk)" >&2; exit 1; }

HOST_TARGET="${CARGO_TARGET_DIR:-$ROOT/core/target}"
case "$HOST_TARGET" in
  /*) ;;
  *) HOST_TARGET="$ROOT/core/$HOST_TARGET" ;;
esac

echo "=== [1/3] host-сборка shrink-ffi и uniffi-bindgen"
(cd core && cargo build -p shrink-ffi --lib --bin uniffi-bindgen)
BINDGEN="$HOST_TARGET/debug/uniffi-bindgen"
HOST_LIB="$HOST_TARGET/debug/libshrink_ffi.so"
[ -x "$BINDGEN" ] || { echo "нет $BINDGEN" >&2; exit 1; }
[ -f "$HOST_LIB" ] || { echo "нет $HOST_LIB" >&2; exit 1; }

echo "=== [2/3] генерация Kotlin-биндингов (UniFFI, package dev.randoteam.shrink.core)"
BINDING_DIR="$ROOT/app/src/main/java/dev/randoteam/shrink/core"
mkdir -p "$BINDING_DIR"
rm -f "$BINDING_DIR/shrink_ffi.kt"
# bindgen вызывает `cargo metadata`, поэтому запускаем из workspace-каталога core.
(cd "$ROOT/core" && "$BINDGEN" generate --library "$HOST_LIB" --language kotlin \
  --out-dir "$ROOT/app/src/main/java" --no-format)
[ -s "$BINDING_DIR/shrink_ffi.kt" ] || { echo "биндинги не сгенерированы" >&2; exit 1; }
echo "bindings: $(wc -l < "$BINDING_DIR/shrink_ffi.kt") строк"

echo "=== [3/3] Android cdylib (cargo ndk, NDK=$NDK, API=$API, ABI: $ABIS)"
TARGETS=()
for abi in $ABIS; do TARGETS+=(-t "$abi"); done
# Удаляем прежние libshrink_ffi.so, чтобы при сужении ABIS не упаковать устаревшую библиотеку.
find "$ROOT/app/src/main/jniLibs" -maxdepth 2 -type f -name 'libshrink_ffi.so' -delete 2>/dev/null || true
(
  cd core
  cargo ndk "${TARGETS[@]}" -P "$API" -o "$ROOT/app/src/main/jniLibs" \
    build --release -p shrink-ffi --lib
)

for abi in $ABIS; do
  out="$ROOT/app/src/main/jniLibs/$abi/libshrink_ffi.so"
  if [ ! -s "$out" ]; then
    echo "build-android-core: не найден результат $out" >&2
    exit 1
  fi
  echo "[$abi] libshrink_ffi.so: $(du -h "$out" | cut -f1)"
done
echo "Android core build finished: Kotlin-биндинги + libshrink_ffi.so ($ABIS)"
