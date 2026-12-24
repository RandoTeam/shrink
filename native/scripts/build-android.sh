#!/usr/bin/env bash
# Кросс-сборка FFmpeg + SVT-AV1 + libaom + libwebp + libjxl под Android NDK.
# Результат: native/prebuilt/android/<abi>/{ffmpeg,ffprobe,libc++_shared.so}
# Требует: bash native/scripts/fetch.sh и установленный NDK.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
NATIVE="$ROOT/native"
SRC="$NATIVE/src"
NDK="${ANDROID_NDK_HOME:-$HOME/Android/Sdk/ndk/29.0.14206865}"
API="${ANDROID_API:-34}"
JOBS="${JOBS:-$(nproc)}"
ABIS="${ABIS:-arm64-v8a x86_64}"
TOOLCHAIN="$NDK/build/cmake/android.toolchain.cmake"
PREBUILT="$NATIVE/prebuilt/android"
LOG_DIR="$NATIVE/build/logs"
mkdir -p "$PREBUILT" "$LOG_DIR"

[ -f "$TOOLCHAIN" ] || { echo "NDK toolchain не найден: $TOOLCHAIN" >&2; exit 1; }
[ -d "$SRC/ffmpeg-8.1.2" ] || { echo "Сначала запустите native/scripts/fetch.sh" >&2; exit 1; }

run_logged() {
  local log=$1; shift
  if ! "$@" >"$log" 2>&1; then
    echo "FAILED: $* (см. $log)" >&2
    tail -40 "$log" >&2
    exit 1
  fi
}

abi_arch() {
  case "$1" in
    arm64-v8a) echo "aarch64" ;;
    x86_64) echo "x86_64" ;;
    armeabi-v7a) echo "arm" ;;
    *) echo "Неизвестный ABI: $1" >&2; exit 1 ;;
  esac
}

abi_triple() {
  case "$1" in
    arm64-v8a) echo "aarch64-linux-android$API" ;;
    x86_64) echo "x86_64-linux-android$API" ;;
    armeabi-v7a) echo "armv7a-linux-androideabi$API" ;;
  esac
}

for ABI in $ABIS; do
  echo "=== Android ABI $ABI ==="
  ARCH="$(abi_arch "$ABI")"
  TRIPLE="$(abi_triple "$ABI")"
  TC_BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
  CC="$TC_BIN/${TRIPLE}-clang"
  CXX="$TC_BIN/${TRIPLE}-clang++"
  AR="$TC_BIN/llvm-ar"
  NM="$TC_BIN/llvm-nm"
  RANLIB="$TC_BIN/llvm-ranlib"
  STRIP="$TC_BIN/llvm-strip"
  OBJCOPY="$TC_BIN/llvm-objcopy"
  SYSROOT="$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot"

  BASE="$NATIVE/build/android/$ABI"
  PREFIX="$BASE/prefix"
  mkdir -p "$BASE" "$PREFIX"

  CMAKE_COMMON=(
    -DCMAKE_TOOLCHAIN_FILE="$TOOLCHAIN"
    -DANDROID_ABI="$ABI"
    -DANDROID_PLATFORM="android-$API"
    -DCMAKE_BUILD_TYPE=Release
    -DCMAKE_INSTALL_PREFIX="$PREFIX"
    -DCMAKE_POSITION_INDEPENDENT_CODE=ON
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5
  )

  # ---------- libwebp (static) ----------
  if [ ! -f "$PREFIX/lib/pkgconfig/libwebp.pc" ]; then
    echo "[$ABI] libwebp"
    run_logged "$LOG_DIR/$ABI-webp-configure.log" \
      cmake -S "$SRC/libwebp-1.6.0" -B "$BASE/webp" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DWEBP_BUILD_ANIM_UTILS=OFF -DWEBP_BUILD_CWEBP=OFF \
        -DWEBP_BUILD_DWEBP=OFF -DWEBP_BUILD_GIF2WEBP=OFF -DWEBP_BUILD_IMG2WEBP=OFF \
        -DWEBP_BUILD_VWEBP=OFF -DWEBP_BUILD_WEBPINFO=OFF -DWEBP_BUILD_WEBPMUX=OFF \
        -DWEBP_BUILD_EXTRAS=OFF
    run_logged "$LOG_DIR/$ABI-webp-build.log" cmake --build "$BASE/webp" -j "$JOBS"
    run_logged "$LOG_DIR/$ABI-webp-install.log" cmake --install "$BASE/webp"
  else
    echo "[$ABI] libwebp уже собран"
  fi

  # ---------- SVT-AV1 (static) ----------
  if [ ! -f "$PREFIX/lib/pkgconfig/SvtAv1Enc.pc" ]; then
    echo "[$ABI] SVT-AV1"
    run_logged "$LOG_DIR/$ABI-svt-configure.log" \
      cmake -S "$SRC/SVT-AV1-v3.1.2" -B "$BASE/svt" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTING=OFF -DBUILD_APPS=OFF \
        -DSVT_AV1_LTO=OFF -DENABLE_NEON=ON -DCOMPILE_C_ONLY=OFF
    run_logged "$LOG_DIR/$ABI-svt-build.log" cmake --build "$BASE/svt" -j "$JOBS"
    run_logged "$LOG_DIR/$ABI-svt-install.log" cmake --install "$BASE/svt"
  else
    echo "[$ABI] SVT-AV1 уже собран"
  fi

  # ---------- libjxl (static, bundled brotli/highway) ----------
  if [ ! -f "$PREFIX/lib/pkgconfig/libjxl.pc" ]; then
    echo "[$ABI] libjxl (может занять несколько минут)"
    run_logged "$LOG_DIR/$ABI-jxl-configure.log" \
      cmake -S "$SRC/libjxl" -B "$BASE/jxl" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DBUILD_TESTING=OFF -DJPEGXL_ENABLE_TOOLS=OFF \
        -DJPEGXL_ENABLE_DOXYGEN=OFF -DJPEGXL_ENABLE_MANPAGES=OFF \
        -DJPEGXL_ENABLE_BENCHMARK=OFF -DJPEGXL_ENABLE_EXAMPLES=OFF \
        -DJPEGXL_ENABLE_JNI=OFF -DJPEGXL_ENABLE_SJPEG=OFF \
        -DJPEGXL_ENABLE_OPENEXR=OFF -DJPEGXL_ENABLE_SKCMS=ON \
        -DJPEGXL_ENABLE_FUZZERS=OFF -DJPEGXL_ENABLE_DEVTOOLS=OFF \
        -DJPEGXL_ENABLE_PLUGINS=OFF -DJPEGXL_BUNDLE_LIBPNG=OFF \
        -DJPEGXL_ENABLE_VIEWERS=OFF -DJPEGXL_ENABLE_JPEGLI=OFF
    run_logged "$LOG_DIR/$ABI-jxl-build.log" cmake --build "$BASE/jxl" -j "$JOBS"
    run_logged "$LOG_DIR/$ABI-jxl-install.log" cmake --install "$BASE/jxl"
  else
    echo "[$ABI] libjxl уже собран"
  fi

  # ---------- libaom (static; энкодер AV1 — AVIF и резервный видео-энкодер) ----------
  if [ ! -f "$PREFIX/lib/pkgconfig/aom.pc" ] && [ ! -f "$PREFIX/lib64/pkgconfig/aom.pc" ]; then
    echo "[$ABI] libaom (может занять несколько минут)"
    case "$ABI" in
      arm64-v8a) AOM_CPU=arm64 ;;
      x86_64) AOM_CPU=x86_64 ;;
      armeabi-v7a) AOM_CPU=armv7 ;;
      *) AOM_CPU=generic ;;
    esac
    run_logged "$LOG_DIR/$ABI-aom-configure.log" \
      cmake -S "$SRC/aom" -B "$BASE/aom" "${CMAKE_COMMON[@]}" \
        -DAOM_TARGET_CPU="$AOM_CPU" -DBUILD_SHARED_LIBS=OFF \
        -DENABLE_TESTS=OFF -DENABLE_EXAMPLES=OFF -DENABLE_TOOLS=OFF \
        -DENABLE_DOCS=OFF -DENABLE_CCACHE=OFF -DCONFIG_LIBYUV=OFF \
        -DCONFIG_AV1_ENCODER=1 -DCONFIG_AV1_DECODER=1
    run_logged "$LOG_DIR/$ABI-aom-build.log" cmake --build "$BASE/aom" -j "$JOBS"
    run_logged "$LOG_DIR/$ABI-aom-install.log" cmake --install "$BASE/aom"
  else
    echo "[$ABI] libaom уже собран"
  fi

  # ---------- libopus (static; кодирование Opus-аудио) ----------
  if [ ! -f "$PREFIX/lib/pkgconfig/opus.pc" ] && [ ! -f "$PREFIX/lib64/pkgconfig/opus.pc" ]; then
    echo "[$ABI] libopus"
    run_logged "$LOG_DIR/$ABI-opus-configure.log" \
      cmake -S "$SRC/libopus-1.6.1" -B "$BASE/opus" "${CMAKE_COMMON[@]}" \
        -DOPUS_BUILD_SHARED_LIBRARY=OFF -DOPUS_BUILD_TESTING=OFF -DOPUS_BUILD_PROGRAMS=OFF \
        -DBUILD_TESTING=OFF -DOPUS_INSTALL_PKG_CONFIG_MODULE=ON -DOPUS_INSTALL_CMAKE_CONFIG_MODULE=ON
    run_logged "$LOG_DIR/$ABI-opus-build.log" cmake --build "$BASE/opus" -j "$JOBS"
    run_logged "$LOG_DIR/$ABI-opus-install.log" cmake --install "$BASE/opus"
  else
    echo "[$ABI] libopus уже собран"
  fi

  # ---------- FFmpeg (static executable) ----------
  # FFmpeg configure не умеет out-of-tree сборку из пути с пробелами,
  # поэтому копируем prefix и исходник в /tmp/opencode (без пробелов).
  FFROOT="/tmp/opencode/shrink-native-$ABI"
  NPREFIX="$FFROOT/prefix"
  # Всегда синхронизируем prefix: в него могли добавиться новые библиотеки (libaom).
  rm -rf "$NPREFIX.tmp"
  cp -a "$PREFIX" "$NPREFIX.tmp"
  find "$NPREFIX.tmp/lib/pkgconfig" "$NPREFIX.tmp/lib64/pkgconfig" -name '*.pc' -exec \
    sed -i "s|$PREFIX|$NPREFIX|g" {} + 2>/dev/null || true
  rm -rf "$NPREFIX"
  mv "$NPREFIX.tmp" "$NPREFIX"
  FFSRC="$FFROOT/ffsrc"
  if [ ! -f "$FFSRC/configure" ]; then
    rm -rf "$FFSRC"
    mkdir -p "$FFSRC"
    cp -a "$SRC/ffmpeg-8.1.2/." "$FFSRC/"
  fi
  FFB="$FFROOT/ffbuild"
  mkdir -p "$FFB"
  ff_rebuild=0
  if [ ! -x "$FFB/ffmpeg" ] || [ ! -x "$FFB/ffprobe" ] || [ ! -f "$FFB/config.h" ]; then
    ff_rebuild=1
  else
    # Android-бинарник нельзя запустить на хосте, поэтому проверяем config.h из сборки.
    for macro in CONFIG_LIBSVTAV1 CONFIG_LIBAOM CONFIG_LIBOPUS CONFIG_LIBJXL CONFIG_LIBWEBP; do
      if ! grep -q "#define $macro 1" "$FFB/config.h"; then
        ff_rebuild=1
        echo "[$ABI] FFmpeg пересборка: в config.h нет $macro"
      fi
    done
  fi
  if [ "$ff_rebuild" -eq 1 ]; then
    rm -rf "$FFB"
    mkdir -p "$FFB"
    echo "[$ABI] FFmpeg configure"
    EXTRA_ARCH=""
    [ "$ABI" = "x86_64" ] && EXTRA_ARCH="--disable-x86asm"
    (
      cd "$FFB"
      export PKG_CONFIG_LIBDIR="$NPREFIX/lib/pkgconfig:$NPREFIX/lib64/pkgconfig"
      export PKG_CONFIG_PATH="$NPREFIX/lib/pkgconfig:$NPREFIX/lib64/pkgconfig"
      run_logged "$LOG_DIR/$ABI-ffmpeg-configure.log" \
        "$FFSRC/configure" \
          --prefix="$NPREFIX" --target-os=android --arch="$ARCH" $EXTRA_ARCH \
          --enable-cross-compile --cc="$CC" --cxx="$CXX" --ar="$AR" --nm="$NM" \
          --ranlib="$RANLIB" --strip="$STRIP" --sysroot="$SYSROOT" \
          --disable-gpl --disable-nonfree --disable-doc --disable-debug \
          --disable-ffplay --enable-static --disable-shared --enable-pic \
          --enable-libsvtav1 --enable-libaom --enable-libopus --enable-libwebp --enable-libjxl \
          --pkg-config=pkg-config --pkg-config-flags="--static" \
          --extra-cflags="-O2 -fPIC -I$NPREFIX/include" \
          --extra-cxxflags="-O2 -fPIC -I$NPREFIX/include" \
          --extra-ldflags="-L$NPREFIX/lib -Wl,-z,max-page-size=16384" \
          --extra-libs="-lc++_shared -llog -lm"
      echo "[$ABI] FFmpeg build"
      run_logged "$LOG_DIR/$ABI-ffmpeg-build.log" make -j "$JOBS" ffmpeg ffprobe
    )
  else
    echo "[$ABI] FFmpeg уже собран (libsvtav1, libaom-av1, libopus, libjxl, libwebp на месте)"
  fi

  OUT="$PREBUILT/$ABI"
  mkdir -p "$OUT"
  cp -f "$FFB/ffmpeg" "$OUT/ffmpeg"
  cp -f "$FFB/ffprobe" "$OUT/ffprobe"
  chmod +x "$OUT/ffmpeg" "$OUT/ffprobe"
  # libc++_shared нужен для статически слинкованных C++ библиотек (libjxl/SVT-AV1).
  case "$ABI" in
    arm64-v8a) LIBMACH="aarch64-linux-android" ;;
    x86_64) LIBMACH="x86_64-linux-android" ;;
    armeabi-v7a) LIBMACH="arm-linux-androideabi" ;;
  esac
  cp -f "$SYSROOT/usr/lib/$LIBMACH/libc++_shared.so" "$OUT/libc++_shared.so"
  # Раскладываем готовые бинарники в jniLibs приложения (имена с префиксом lib*).
  APP_JNI="$ROOT/app/src/main/jniLibs/$ABI"
  if [ -d "$ROOT/app/src/main" ]; then
    mkdir -p "$APP_JNI"
    cp -f "$OUT/ffmpeg" "$APP_JNI/libffmpeg.so"
    cp -f "$OUT/ffprobe" "$APP_JNI/libffprobe.so"
    cp -f "$OUT/libc++_shared.so" "$APP_JNI/libc++_shared.so"
  fi
  echo "[$ABI] готово: $(du -h "$OUT/ffmpeg" | cut -f1) ffmpeg"
done

echo "Android native build finished: $PREBUILT"
