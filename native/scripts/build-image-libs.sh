#!/usr/bin/env bash
# Сборка статических image-библиотек из закреплённых исходников native/src:
#   libjpeg-turbo (из third_party libjxl), libde265, libheif, libavif, libultrahdr, LibRaw.
# Плюс host: libaom (для host libheif/libavif) и те же библиотеки.
# Результаты:
#   native/prebuilt/android/<abi>/image-libs/{lib,include}
#   native/host/image-libs/{lib,include}
# Только LGPL/BSD/Apache-компоненты; GPL-опции (x265 и т.п.) отключены.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
NATIVE="$ROOT/native"
SRC="$NATIVE/src"
BUILD_ROOT="$NATIVE/build/image-libs"
LOG_DIR="$BUILD_ROOT/logs"
mkdir -p "$BUILD_ROOT" "$LOG_DIR"

JOBS="${JOBS:-$(nproc)}"
API="${ANDROID_API:-34}"
ABIS="${ABIS:-arm64-v8a x86_64}"
COMPONENTS="${COMPONENTS:-all}"

run_logged() {
  local log=$1; shift
  if ! "$@" >"$log" 2>&1; then
    echo "FAILED: $*" >&2
    echo "--- log tail: $log" >&2
    tail -30 "$log" >&2 || true
    exit 1
  fi
}

has_lib() {
  local prefix=$1 name=$2
  [ -f "$prefix/lib/$name" ] || [ -f "$prefix/lib64/$name" ]
}

want() {
  [ "$COMPONENTS" = "all" ] || [[ ",$COMPONENTS," == *",$1,"* ]]
}

# ---------- общие источники ----------
AOM_SRC="$SRC/aom"
JPEG_SRC="$SRC/libjxl/third_party/libjpeg-turbo"
DE265_SRC="$SRC/libde265-1.0.16"
HEIF_SRC="$SRC/libheif-1.23.7"
AVIF_SRC="$SRC/libavif-1.4.2"
UHDR_SRC="$SRC/libultrahdr-2.0.2"
RAW_SRC="$SRC/LibRaw-0.22.3"
for d in "$AOM_SRC" "$JPEG_SRC" "$DE265_SRC" "$HEIF_SRC" "$AVIF_SRC" "$UHDR_SRC" "$RAW_SRC"; do
  [ -d "$d" ] || { echo "нет исходников: $d (запустите native/scripts/fetch.sh)" >&2; exit 1; }
done

write_libraw_pc() {
  local prefix=$1 dir=$2
  mkdir -p "$dir"
  cat >"$dir/libraw.pc" <<EOF
prefix=$prefix
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libraw
Description: Raw image decoder library
Version: 0.22.3
Libs: -L\${libdir} -lraw -lstdc++
Libs.private: -lm
Cflags: -I\${includedir}/libraw -I\${includedir}
EOF
  cat >"$dir/libraw_r.pc" <<EOF
prefix=$prefix
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libraw_r
Description: Raw image decoder library (thread-safe)
Version: 0.22.3
Libs: -L\${libdir} -lraw_r -lstdc++ -lpthread
Libs.private: -lm
Cflags: -I\${includedir}/libraw -I\${includedir}
EOF
}

# libavif с BUILD_SHARED_LIBS=OFF пытается склеить libavif.a через `ar -M` MRI-скрипт,
# а путь проекта содержит пробелы — скрипт `ar` ломается. Поэтому собираем цель `avif`
# (полноценный статический архив) и устанавливаем вручную; aom подключается через
# Requires.private в libavif.pc (AVIF_CODEC_AOM=SYSTEM в сборку не входит).
install_avif_manual() {
  local build=$1 src=$2 prefix=$3 pc_dir=$4
  local lib
  lib="$(find "$build" -maxdepth 3 -name 'libavif_internal.a' | head -n 1 || true)"
  if [ -z "$lib" ]; then
    lib="$(find "$build" -maxdepth 3 -name 'libavif.a' | head -n 1 || true)"
  fi
  [ -n "$lib" ] || { echo "не найден статический архив libavif в $build" >&2; exit 1; }
  mkdir -p "$prefix/lib" "$prefix/include/avif" "$pc_dir"
  cp -f "$lib" "$prefix/lib/libavif.a"
  cp -f "$src"/include/avif/*.h "$prefix/include/avif/"
  cat >"$pc_dir/libavif.pc" <<EOF
prefix=$prefix
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libavif
Description: AVIF image format library (AOM codec)
Version: 1.4.2
Requires.private: aom
Libs: -L\${libdir} -lavif
Libs.private: -lm -lpthread
Cflags: -I\${includedir}
EOF
}

write_uhdr_pc() {
  local prefix=$1 dir=$2
  mkdir -p "$dir"
  cat >"$dir/libuhdr.pc" <<EOF
prefix=$prefix
exec_prefix=\${prefix}
libdir=\${exec_prefix}/lib
includedir=\${prefix}/include

Name: libuhdr
Description: Ultra HDR library
Version: 2.0.2
Libs: -L\${libdir} -luhdr
Libs.private: -lstdc++ -ljpeg -lpthread -lm
Cflags: -I\${includedir}
EOF
}

# Собирает LibRaw вручную (autotools недоступен): libraw.a (-DLIBRAW_NOTHREADS)
# и libraw_r.a (thread-safe) из src/*.cpp (кроме *_ph.cpp).
build_libraw() {
  local raw_src=$1 cxx=$2 ar=$3 prefix=$4 base=$5 pc_dir=$6
  if [ ! -f "$prefix/lib/libraw.a" ] || [ ! -f "$prefix/lib/libraw_r.a" ]; then
    echo "  LibRaw (ручная сборка)"
    local files=()
    while IFS= read -r f; do files+=("$f"); done < <(find "$raw_src/src" -name '*.cpp' ! -name '*_ph.cpp' | sort)
    for variant in nothreads threads; do
      local objdir="$base/libraw/$variant"
      rm -rf "$objdir"; mkdir -p "$objdir"
      local flags=(-O2 -fPIC -w "-I$raw_src" "-I$raw_src/libraw")
      local target
      if [ "$variant" = nothreads ]; then
        flags+=(-DLIBRAW_NOTHREADS); target=libraw.a
      else
        flags+=(-pthread); target=libraw_r.a
      fi
      local logfile="$LOG_DIR/libraw-$variant-compile.log"
      : >"$logfile"
      printf '%s\0' "${files[@]}" | xargs -0 -P "$JOBS" -I{} bash -c '
        src="$1"; outdir="$2"; raw="$3"; log="$4"; shift 4
        rel=${src#"$raw"/src/}
        obj="$outdir/${rel//\//_}.o"
        "$@" -c "$src" -o "$obj" >>"$log" 2>&1
      ' _ {} "$objdir" "$raw_src" "$logfile" "$cxx" "${flags[@]}"
      run_logged "$LOG_DIR/libraw-$variant-ar.log" "$ar" rcs "$objdir/$target" "$objdir"/*.o
      mkdir -p "$prefix/lib"
      cp -f "$objdir/$target" "$prefix/lib/$target"
    done
  else
    echo "  LibRaw уже собран"
  fi
  mkdir -p "$prefix/include/libraw"
  cp -f "$raw_src"/libraw/*.h "$prefix/include/libraw/"
  write_libraw_pc "$prefix" "$pc_dir"
}

# ============================ ANDROID ============================
sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1; fi
}

build_android() {
  local SDK NDK TOOLCHAIN
  SDK="$(sdk_dir)"
  NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
  if [ -z "$NDK" ] && [ -n "$SDK" ]; then
    if [ -d "$SDK/ndk/29.0.14206865" ]; then NDK="$SDK/ndk/29.0.14206865"; else NDK="$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n 1 || true)"; fi
  fi
  if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then echo "не найден Android NDK" >&2; exit 1; fi
  TOOLCHAIN="$NDK/build/cmake/android.toolchain.cmake"
  [ -f "$TOOLCHAIN" ] || { echo "нет toolchain: $TOOLCHAIN" >&2; exit 1; }

  for ABI in $ABIS; do
    echo "=== Android image-libs: $ABI ==="
    local PREFIX="$NATIVE/prebuilt/android/$ABI/image-libs"
    local SYS_PREFIX="$NATIVE/build/android/$ABI/prefix"
    local BASE="$BUILD_ROOT/$ABI"
    mkdir -p "$PREFIX/lib/pkgconfig" "$PREFIX/include" "$BASE"
    has_lib "$SYS_PREFIX" libaom.a || { echo "нет $SYS_PREFIX/lib/libaom.a — сначала native/scripts/build-android.sh" >&2; exit 1; }

    local ARCH ABI_TRIPLE
    case "$ABI" in
      arm64-v8a) ARCH=aarch64; ABI_TRIPLE="aarch64-linux-android$API" ;;
      x86_64) ARCH=x86_64; ABI_TRIPLE="x86_64-linux-android$API" ;;
      *) echo "неизвестный ABI: $ABI" >&2; exit 1 ;;
    esac
    local TC_BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
    local CC="$TC_BIN/${ABI_TRIPLE}-clang" CXX="$TC_BIN/${ABI_TRIPLE}-clang++"
    local AR="$TC_BIN/llvm-ar"

    local CMAKE_COMMON=(
      -DCMAKE_TOOLCHAIN_FILE="$TOOLCHAIN"
      -DANDROID_ABI="$ABI"
      -DANDROID_PLATFORM="android-$API"
      -DCMAKE_BUILD_TYPE=Release
      -DCMAKE_INSTALL_PREFIX="$PREFIX"
      -DCMAKE_PREFIX_PATH="$PREFIX;$SYS_PREFIX"
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON
      -DCMAKE_POLICY_VERSION_MINIMUM=3.5
    )
    export PKG_CONFIG_LIBDIR="$PREFIX/lib/pkgconfig:$PREFIX/lib64/pkgconfig:$SYS_PREFIX/lib/pkgconfig:$SYS_PREFIX/lib64/pkgconfig"
    export PKG_CONFIG_PATH=""

    if want jpeg; then
      if ! has_lib "$PREFIX" libjpeg.a && [ ! -f "$PREFIX/include/jpeglib.h" ]; then
        echo "  libjpeg-turbo"
        run_logged "$LOG_DIR/$ABI-jpeg-configure.log" cmake -S "$JPEG_SRC" -B "$BASE/jpeg" "${CMAKE_COMMON[@]}" \
          -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_TURBOJPEG=OFF -DWITH_SIMD=OFF -DWITH_TOOLS=OFF -DWITH_JAVA=OFF
        run_logged "$LOG_DIR/$ABI-jpeg-build.log" cmake --build "$BASE/jpeg" -j "$JOBS"
        run_logged "$LOG_DIR/$ABI-jpeg-install.log" cmake --install "$BASE/jpeg"
      else
        echo "  libjpeg-turbo уже собран"
      fi
    fi

    if want de265; then
      if ! has_lib "$PREFIX" libde265.a; then
        echo "  libde265"
        run_logged "$LOG_DIR/$ABI-de265-configure.log" cmake -S "$DE265_SRC" -B "$BASE/de265" "${CMAKE_COMMON[@]}" \
          -DBUILD_SHARED_LIBS=OFF -DENABLE_SDL=OFF -DENABLE_ENCODER=OFF -DENABLE_DECODER=ON
        run_logged "$LOG_DIR/$ABI-de265-build.log" cmake --build "$BASE/de265" -j "$JOBS"
        run_logged "$LOG_DIR/$ABI-de265-install.log" cmake --install "$BASE/de265"
      else
        echo "  libde265 уже собран"
      fi
    fi

    if want heif; then
      if ! has_lib "$PREFIX" libheif.a; then
        echo "  libheif"
        run_logged "$LOG_DIR/$ABI-heif-configure.log" cmake -S "$HEIF_SRC" -B "$BASE/heif" "${CMAKE_COMMON[@]}" \
          -DBUILD_SHARED_LIBS=OFF -DWITH_LIBDE265=ON -DWITH_X265=OFF -DWITH_KVAZAAR=OFF -DWITH_UVG266=OFF \
          -DWITH_VVDEC=OFF -DWITH_VVENC=OFF -DWITH_X264=OFF -DWITH_OpenH264_DECODER=OFF -DWITH_DAV1D=OFF \
          -DWITH_AOM_DECODER=ON -DWITH_AOM_ENCODER=ON -DWITH_SvtEnc=OFF -DWITH_RAV1E=OFF \
          -DWITH_JPEG_DECODER=OFF -DWITH_JPEG_ENCODER=OFF -DWITH_OpenJPEG_DECODER=OFF -DWITH_OpenJPEG_ENCODER=OFF \
          -DWITH_FFMPEG_DECODER=OFF -DWITH_OPENJPH_ENCODER=OFF -DWITH_LIBSHARPYUV=OFF \
          -DENABLE_PLUGIN_LOADING=OFF -DWITH_EXAMPLES=OFF -DWITH_GDK_PIXBUF=OFF \
          -DBUILD_TESTING=OFF -DBUILD_DOCUMENTATION=OFF -DBUILD_DEVELOPMENT_TOOLS=OFF -DWITH_FUZZERS=OFF \
          -DLIBDE265_INCLUDE_DIR="$PREFIX/include" -DLIBDE265_LIBRARY="$PREFIX/lib/libde265.a" \
          -DAOM_INCLUDE_DIR="$SYS_PREFIX/include" -DAOM_LIBRARY="$SYS_PREFIX/lib/libaom.a"
        run_logged "$LOG_DIR/$ABI-heif-build.log" cmake --build "$BASE/heif" -j "$JOBS"
        run_logged "$LOG_DIR/$ABI-heif-install.log" cmake --install "$BASE/heif"
      else
        echo "  libheif уже собран"
      fi
    fi

    if want avif; then
      if ! has_lib "$PREFIX" libavif.a; then
        echo "  libavif"
        # Findaom.cmake использует find_path/find_library с PATHS от pkg-config, что не
        # работает при NDK toolchain (find root modes ONLY) — задаём пути aom явно.
        run_logged "$LOG_DIR/$ABI-avif-configure.log" cmake -S "$AVIF_SRC" -B "$BASE/avif" "${CMAKE_COMMON[@]}" \
          -DBUILD_SHARED_LIBS=OFF -DAVIF_CODEC_AOM=SYSTEM -DAVIF_CODEC_DAV1D=OFF -DAVIF_CODEC_LIBGAV1=OFF \
          -DAVIF_CODEC_RAV1E=OFF -DAVIF_CODEC_SVT=OFF -DAVIF_CODEC_AVM=OFF -DAVIF_LIBYUV=OFF \
          -DAVIF_LIBSHARPYUV=OFF -DAVIF_LIBXML2=OFF -DAVIF_BUILD_TESTS=OFF -DAVIF_BUILD_APPS=OFF -DAVIF_ENABLE_WERROR=OFF \
          -DAOM_INCLUDE_DIR="$SYS_PREFIX/include" -DAOM_LIBRARY="$SYS_PREFIX/lib/libaom.a"
        run_logged "$LOG_DIR/$ABI-avif-build.log" cmake --build "$BASE/avif" --target avif -j "$JOBS"
        install_avif_manual "$BASE/avif" "$AVIF_SRC" "$PREFIX" "$PREFIX/lib/pkgconfig"
      else
        echo "  libavif уже собран"
      fi
    fi

    if want uhdr; then
      if ! has_lib "$PREFIX" libuhdr.a; then
        echo "  libultrahdr"
        has_lib "$PREFIX" libjpeg.a || { echo "libultrahdr требует libjpeg.a" >&2; exit 1; }
        run_logged "$LOG_DIR/$ABI-uhdr-configure.log" cmake -S "$UHDR_SRC" -B "$BASE/uhdr" "${CMAKE_COMMON[@]}" \
          -DBUILD_SHARED_LIBS=OFF -DUHDR_BUILD_DEPS=OFF -DUHDR_BUILD_EXAMPLES=OFF -DUHDR_BUILD_TESTS=OFF \
          -DUHDR_BUILD_BENCHMARK=OFF -DUHDR_BUILD_FUZZERS=OFF -DUHDR_BUILD_JAVA=OFF -DUHDR_ENABLE_HEIF=OFF \
          -DUHDR_ENABLE_GLES=OFF -DUHDR_ENABLE_WERROR=OFF -DUHDR_ENABLE_INSTALL=ON \
          -DJPEG_INCLUDE_DIR="$PREFIX/include" -DJPEG_LIBRARY="$PREFIX/lib/libjpeg.a"
        run_logged "$LOG_DIR/$ABI-uhdr-build.log" cmake --build "$BASE/uhdr" -j "$JOBS"
        # При кросс-компиляции CMakeLists принудительно отключает install — копируем вручную.
        local lib
        lib="$(find "$BASE/uhdr" -name 'libuhdr.a' -o -name 'libultrahdr.a' | head -n 1 || true)"
        [ -n "$lib" ] || { echo "не найден libuhdr.a в $BASE/uhdr" >&2; exit 1; }
        cp -f "$lib" "$PREFIX/lib/libuhdr.a"
        cp -f "$UHDR_SRC/ultrahdr_api.h" "$PREFIX/include/ultrahdr_api.h"
      else
        echo "  libultrahdr уже собран"
      fi
      write_uhdr_pc "$PREFIX" "$PREFIX/lib/pkgconfig"
    fi

    if want raw; then
      build_libraw "$RAW_SRC" "$CXX" "$AR" "$PREFIX" "$BASE" "$PREFIX/lib/pkgconfig"
    fi
  done
}

# ============================== HOST ==============================
build_host() {
  local PREFIX="$NATIVE/host/image-libs"
  local BASE="$BUILD_ROOT/host"
  mkdir -p "$PREFIX/lib/pkgconfig" "$PREFIX/include" "$BASE"
  echo "=== Host image-libs ==="
  local CMAKE_COMMON=(
    -DCMAKE_BUILD_TYPE=Release
    -DCMAKE_INSTALL_PREFIX="$PREFIX"
    -DCMAKE_PREFIX_PATH="$PREFIX"
    -DCMAKE_POSITION_INDEPENDENT_CODE=ON
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5
  )
  export PKG_CONFIG_LIBDIR="$PREFIX/lib/pkgconfig:$PREFIX/lib64/pkgconfig"
  export PKG_CONFIG_PATH="$"

  if want aom; then
    if ! has_lib "$PREFIX" libaom.a; then
      echo "  libaom (host)"
      run_logged "$LOG_DIR/host-aom-configure.log" cmake -S "$AOM_SRC" -B "$BASE/aom" "${CMAKE_COMMON[@]}" \
        -DAOM_TARGET_CPU=generic -DBUILD_SHARED_LIBS=OFF -DENABLE_TESTS=OFF -DENABLE_EXAMPLES=OFF \
        -DENABLE_TOOLS=OFF -DENABLE_DOCS=OFF -DENABLE_CCACHE=OFF -DCONFIG_LIBYUV=OFF \
        -DCONFIG_AV1_ENCODER=1 -DCONFIG_AV1_DECODER=1
      run_logged "$LOG_DIR/host-aom-build.log" cmake --build "$BASE/aom" -j "$JOBS"
      run_logged "$LOG_DIR/host-aom-install.log" cmake --install "$BASE/aom"
    else
      echo "  libaom уже собран"
    fi
  fi

  if want jpeg; then
    if ! has_lib "$PREFIX" libjpeg.a && [ ! -f "$PREFIX/include/jpeglib.h" ]; then
      echo "  libjpeg-turbo (host)"
      run_logged "$LOG_DIR/host-jpeg-configure.log" cmake -S "$JPEG_SRC" -B "$BASE/jpeg" "${CMAKE_COMMON[@]}" \
        -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_TURBOJPEG=OFF -DWITH_SIMD=OFF -DWITH_TOOLS=OFF -DWITH_JAVA=OFF
      run_logged "$LOG_DIR/host-jpeg-build.log" cmake --build "$BASE/jpeg" -j "$JOBS"
      run_logged "$LOG_DIR/host-jpeg-install.log" cmake --install "$BASE/jpeg"
    else
      echo "  libjpeg-turbo уже собран"
    fi
  fi

  if want de265; then
    if ! has_lib "$PREFIX" libde265.a; then
      echo "  libde265 (host)"
      run_logged "$LOG_DIR/host-de265-configure.log" cmake -S "$DE265_SRC" -B "$BASE/de265" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DENABLE_SDL=OFF -DENABLE_ENCODER=OFF -DENABLE_DECODER=ON
      run_logged "$LOG_DIR/host-de265-build.log" cmake --build "$BASE/de265" -j "$JOBS"
      run_logged "$LOG_DIR/host-de265-install.log" cmake --install "$BASE/de265"
    else
      echo "  libde265 уже собран"
    fi
  fi

  if want heif; then
    if ! has_lib "$PREFIX" libheif.a; then
      echo "  libheif (host)"
      run_logged "$LOG_DIR/host-heif-configure.log" cmake -S "$HEIF_SRC" -B "$BASE/heif" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DWITH_LIBDE265=ON -DWITH_X265=OFF -DWITH_KVAZAAR=OFF -DWITH_UVG266=OFF \
        -DWITH_VVDEC=OFF -DWITH_VVENC=OFF -DWITH_X264=OFF -DWITH_OpenH264_DECODER=OFF -DWITH_DAV1D=OFF \
        -DWITH_AOM_DECODER=ON -DWITH_AOM_ENCODER=ON -DWITH_SvtEnc=OFF -DWITH_RAV1E=OFF \
        -DWITH_JPEG_DECODER=OFF -DWITH_JPEG_ENCODER=OFF -DWITH_OpenJPEG_DECODER=OFF -DWITH_OpenJPEG_ENCODER=OFF \
        -DWITH_FFMPEG_DECODER=OFF -DWITH_OPENJPH_ENCODER=OFF -DWITH_LIBSHARPYUV=OFF \
        -DENABLE_PLUGIN_LOADING=OFF -DWITH_EXAMPLES=OFF -DWITH_GDK_PIXBUF=OFF \
        -DBUILD_TESTING=OFF -DBUILD_DOCUMENTATION=OFF -DBUILD_DEVELOPMENT_TOOLS=OFF -DWITH_FUZZERS=OFF \
        -DLIBDE265_INCLUDE_DIR="$PREFIX/include" -DLIBDE265_LIBRARY="$PREFIX/lib/libde265.a" \
        -DAOM_INCLUDE_DIR="$PREFIX/include" -DAOM_LIBRARY="$PREFIX/lib/libaom.a"
      run_logged "$LOG_DIR/host-heif-build.log" cmake --build "$BASE/heif" -j "$JOBS"
      run_logged "$LOG_DIR/host-heif-install.log" cmake --install "$BASE/heif"
    else
      echo "  libheif уже собран"
    fi
  fi

  if want avif; then
    if ! has_lib "$PREFIX" libavif.a; then
      echo "  libavif (host)"
      run_logged "$LOG_DIR/host-avif-configure.log" cmake -S "$AVIF_SRC" -B "$BASE/avif" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DAVIF_CODEC_AOM=SYSTEM -DAVIF_CODEC_DAV1D=OFF -DAVIF_CODEC_LIBGAV1=OFF \
        -DAVIF_CODEC_RAV1E=OFF -DAVIF_CODEC_SVT=OFF -DAVIF_CODEC_AVM=OFF -DAVIF_LIBYUV=OFF \
        -DAVIF_LIBSHARPYUV=OFF -DAVIF_LIBXML2=OFF -DAVIF_BUILD_TESTS=OFF -DAVIF_BUILD_APPS=OFF -DAVIF_ENABLE_WERROR=OFF
      run_logged "$LOG_DIR/host-avif-build.log" cmake --build "$BASE/avif" --target avif -j "$JOBS"
      install_avif_manual "$BASE/avif" "$AVIF_SRC" "$PREFIX" "$PREFIX/lib/pkgconfig"
    else
      echo "  libavif уже собран"
    fi
  fi

  if want uhdr; then
    if ! has_lib "$PREFIX" libuhdr.a && ! has_lib "$PREFIX" libultrahdr.a; then
      echo "  libultrahdr (host)"
      has_lib "$PREFIX" libjpeg.a || { echo "libultrahdr требует libjpeg.a" >&2; exit 1; }
      run_logged "$LOG_DIR/host-uhdr-configure.log" cmake -S "$UHDR_SRC" -B "$BASE/uhdr" "${CMAKE_COMMON[@]}" \
        -DBUILD_SHARED_LIBS=OFF -DUHDR_BUILD_DEPS=OFF -DUHDR_BUILD_EXAMPLES=OFF -DUHDR_BUILD_TESTS=OFF \
        -DUHDR_BUILD_BENCHMARK=OFF -DUHDR_BUILD_FUZZERS=OFF -DUHDR_BUILD_JAVA=OFF -DUHDR_ENABLE_HEIF=OFF \
        -DUHDR_ENABLE_GLES=OFF -DUHDR_ENABLE_WERROR=OFF -DUHDR_ENABLE_INSTALL=ON \
        -DJPEG_INCLUDE_DIR="$PREFIX/include" -DJPEG_LIBRARY="$PREFIX/lib/libjpeg.a"
      run_logged "$LOG_DIR/host-uhdr-build.log" cmake --build "$BASE/uhdr" -j "$JOBS"
      local lib
      lib="$(find "$BASE/uhdr" -name 'libuhdr.a' -o -name 'libultrahdr.a' | head -n 1 || true)"
      [ -n "$lib" ] || { echo "не найден libuhdr.a в $BASE/uhdr" >&2; exit 1; }
      cp -f "$lib" "$PREFIX/lib/libuhdr.a"
      cp -f "$UHDR_SRC/ultrahdr_api.h" "$PREFIX/include/ultrahdr_api.h"
    else
      echo "  libultrahdr уже собран"
    fi
    write_uhdr_pc "$PREFIX" "$PREFIX/lib/pkgconfig"
  fi

  if want raw; then
    build_libraw "$RAW_SRC" g++ ar "$PREFIX" "$BASE" "$PREFIX/lib/pkgconfig"
  fi
}

build_host
build_android

echo
echo "=== Итог build-image-libs ==="
for ABI in $ABIS; do
  PREFIX="$NATIVE/prebuilt/android/$ABI/image-libs"
  echo "[android/$ABI] $(ls "$PREFIX/lib" 2>/dev/null | grep -E '\.(a|so)$' | tr '\n' ' ')"
done
echo "[host] $(ls "$NATIVE/host/image-libs/lib" 2>/dev/null | grep -E '\.(a|so)$' | tr '\n' ' ')"
echo "build-image-libs finished"
