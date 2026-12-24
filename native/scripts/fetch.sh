#!/usr/bin/env bash
# Скачивает и распаковывает закреплённые исходники из native/versions.lock в native/src,
# проверяя sha256. libjxl клонируется с сабмодулями на закреплённом теге v0.13.0.
# libaom (googlesource archive) распаковывается без strip-components (файлы в корне архива).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
NATIVE="$ROOT/native"
LOCK="$NATIVE/versions.lock"
DL="$NATIVE/.downloads"
SRC="$NATIVE/src"
mkdir -p "$DL" "$SRC"

want_tar() {
  local component=$1 version=$2 url=$3 sha=$4 dest=$5 strip=${6:-1}
  local archive="$DL/$component-$version.tar.gz"
  if [ -d "$SRC/$dest" ]; then
    echo "[fetch] $component уже распакован"
    return
  fi
  if [ ! -f "$archive" ]; then
    echo "[fetch] downloading $component $version"
    curl -fL --retry 3 -o "$archive.part" "$url"
    mv "$archive.part" "$archive"
  fi
  if [ -z "$sha" ]; then
    echo "нет sha256 в versions.lock для $component" >&2
    exit 1
  fi
  echo "$sha  $archive" | sha256sum -c - >/dev/null || { echo "sha256 mismatch: $component" >&2; exit 1; }
  mkdir -p "$SRC/$dest"
  tar -xzf "$archive" -C "$SRC/$dest" --strip-components="$strip"
  echo "[fetch] $component -> native/src/$dest"
}

while IFS='|' read -r component kind version url sha license dest; do
  case "$component" in \#*|"") continue ;; esac
  if [ "$kind" = "tar" ]; then
    strip=1
    if [ "$component" = "libaom" ]; then
      strip=0
    fi
    want_tar "$component" "$version" "$url" "$sha" "$dest" "$strip"
  fi
done < "$LOCK"

# libjxl с сабмодулями (brotli, highway, lcms и т.д.), git-тег v0.13.0.
if [ ! -d "$SRC/libjxl/.git" ]; then
  echo "[fetch] cloning libjxl (с сабмодулями, может занять время)"
  rm -rf "$SRC/libjxl"
  git clone --depth 1 --branch v0.13.0 --recurse-submodules --shallow-submodules \
    https://github.com/libjxl/libjxl.git "$SRC/libjxl"
else
  echo "[fetch] libjxl уже склонирован"
fi
echo "[fetch] готово"
