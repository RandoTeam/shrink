#!/usr/bin/env bash
# Проверяет, что все ELF в переданных каталогах (по умолчанию native/prebuilt/android и
# app/src/main/jniLibs) имеют LOAD-сегменты с выравниванием 16 КБ (0x4000).
# Использование: bash scripts/check-16kb.sh [каталог ...]
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$#" -gt 0 ]; then
  dirs=("$@")
else
  dirs=(native/prebuilt/android app/src/main/jniLibs)
fi

READELF="${READELF:-}"
if [ -z "$READELF" ]; then
  if command -v llvm-readelf >/dev/null 2>&1; then
    READELF=llvm-readelf
  elif command -v readelf >/dev/null 2>&1; then
    READELF=readelf
  else
    echo "check-16kb: не найден readelf/llvm-readelf" >&2
    exit 1
  fi
fi

is_elf() {
  [ -f "$1" ] && [ "$(head -c 4 "$1" 2>/dev/null | od -An -tx1 | tr -d ' \n')" = "7f454c46" ]
}

total=0
failed=0
for dir in "${dirs[@]}"; do
  if [ ! -d "$dir" ]; then
    echo "FAIL: каталог не найден: $dir" >&2
    failed=1
    continue
  fi
  found_in_dir=0
  while IFS= read -r -d '' file; do
    is_elf "$file" || continue
    found_in_dir=$((found_in_dir + 1))
    total=$((total + 1))
    aligns=$("$READELF" -lW "$file" 2>/dev/null | awk '$1 == "LOAD" { print $NF }' | tr 'A-F' 'a-f' | sort -u)
    if [ -z "$aligns" ]; then
      echo "FAIL: нет LOAD-сегментов: $file" >&2
      failed=1
      continue
    fi
    bad=$(printf '%s\n' "$aligns" | grep -v '^0x4000$' || true)
    if [ -n "$bad" ]; then
      echo "FAIL: не 0x4000 ($(echo "$bad" | tr '\n' ' ')): $file" >&2
      failed=1
    fi
  done < <(find "$dir" -type f -print0 | sort -z)
  if [ "$found_in_dir" -eq 0 ]; then
    echo "FAIL: в каталоге нет ELF-файлов: $dir" >&2
    failed=1
  fi
done

if [ "$failed" -ne 0 ]; then
  echo "16KB FAIL: проверено ELF: $total" >&2
  exit 1
fi
if [ "$total" -eq 0 ]; then
  echo "16KB FAIL: ELF-файлы не найдены" >&2
  exit 1
fi
echo "16KB OK: ELF $total, все LOAD-сегменты выровнены на 0x4000"
