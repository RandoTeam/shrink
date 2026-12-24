#!/usr/bin/env bash
# Проверка локализации Shrink (G5.1): EN default + RU, отсутствие кириллических
# литералов в Kotlin-коде приложения и согласованность строковых ресурсов.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
python3 - "$ROOT" <<'PY'
import pathlib, re, sys, xml.etree.ElementTree as ET
from collections import Counter

root = pathlib.Path(sys.argv[1])
java_root = root / "app/src/main/java/dev/randoteam/shrink"
cyr = re.compile(r"[А-Яа-яЁё]")

def scan_strings(src):
    """Возвращает тексты строковых литералов (вместе с ${...}) вне комментариев."""
    out = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            i = n if j < 0 else j + 1
            continue
        if c == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
            continue
        if src.startswith('"""', i):
            j = src.find('"""', i + 3)
            out.append(src[i + 3 : n if j < 0 else j])
            i = n if j < 0 else j + 3
            continue
        if c == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == '"':
                    break
                j += 1
            out.append(src[i + 1 : j])
            i = j + 1
            continue
        i += 1
    return out

korean_err = []
for path in sorted(java_root.rglob("*.kt")):
    if path.name == "shrink_ffi.kt":
        continue
    src = path.read_text(encoding="utf-8")
    for literal in scan_strings(src):
        if cyr.search(literal):
            line = src.count("\n", 0, src.find(literal)) + 1
            korean_err.append(f"{path.relative_to(root)}:{line}: {literal[:80]!r}")
if korean_err:
    print("FAIL: кириллические строковые литералы в Kotlin (вынесите в res/values-ru):", file=sys.stderr)
    for item in korean_err[:30]:
        print("  " + item, file=sys.stderr)
    raise SystemExit(1)

values = root / "app/src/main/res/values/strings.xml"
values_ru = root / "app/src/main/res/values-ru/strings.xml"
for path in (values, values_ru):
    if not path.is_file():
        print(f"FAIL: нет {path}", file=sys.stderr)
        raise SystemExit(1)

def parse_strings(path):
    raw = path.read_text(encoding="utf-8")
    names = re.findall(r'<string name="([^"]+)"', raw)
    dup = [k for k, v in Counter(names).items() if v > 1]
    if dup:
        print(f"FAIL: дубликаты ресурсов в {path.relative_to(root)}: {dup[:5]}", file=sys.stderr)
        raise SystemExit(1)
    tree = ET.parse(path)
    return {e.attrib["name"]: (e.text or "") for e in tree.getroot().findall("string")}

en = parse_strings(values)
ru = parse_strings(values_ru)
if set(en) != set(ru):
    print("FAIL: набор строк EN/RU не совпадает:", file=sys.stderr)
    print("  missing in RU:", sorted(set(en) - set(ru))[:10], file=sys.stderr)
    print("  missing in EN:", sorted(set(ru) - set(en))[:10], file=sys.stderr)
    raise SystemExit(1)
for name, value in en.items():
    if not value.strip():
        print(f"FAIL: пустая EN-строка {name}", file=sys.stderr)
        raise SystemExit(1)
    if cyr.search(value):
        print(f"FAIL: кириллица в EN default {name}: {value[:80]!r}", file=sys.stderr)
        raise SystemExit(1)
if not any(cyr.search(v) for v in ru.values()):
    print("FAIL: RU-ресурсы не содержат переведённых строк", file=sys.stderr)
    raise SystemExit(1)

locales = (root / "app/src/main/res/xml/locales_config.xml").read_text(encoding="utf-8")
for locale in ("ru", "en"):
    if f'android:name="{locale}"' not in locales:
        print(f"FAIL: locales_config без {locale}", file=sys.stderr)
        raise SystemExit(1)

# Все обращения AppText.str(R.string.key) должны существовать.
used = set()
for path in sorted(java_root.rglob("*.kt")):
    if path.name == "shrink_ffi.kt":
        continue
    used.update(re.findall(r"R\.string\.([A-Za-z0-9_]+)", path.read_text(encoding="utf-8")))
missing = sorted(k for k in used if k not in en)
if missing:
    print("FAIL: R.string.* без ресурса:", missing[:10], file=sys.stderr)
    raise SystemExit(1)

print(f"Localization OK ({len(en)} strings, EN default + RU, 0 Cyrillic literals)")
PY
