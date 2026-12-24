#!/usr/bin/env python3
"""Check local Markdown links and images referenced from documentation files."""

from __future__ import annotations

import re
import sys
from pathlib import Path
from urllib.parse import unquote

MD_LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
HTML_IMG_RE = re.compile(r"""<img\b[^>]*\bsrc\s*=\s*["']([^"']+)["']""", re.IGNORECASE)
SCHEME_RE = re.compile(r"^[a-zA-Z][a-zA-Z0-9+.-]*:")
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def extract_targets(text: str) -> list[str]:
    targets = []
    for match in MD_LINK_RE.finditer(text):
        target = match.group(1).strip()
        if target.startswith("<") and target.endswith(">"):
            target = target[1:-1].strip()
        # Strip optional Markdown title: path "title" / path 'title'
        parts = target.split()
        if parts:
            target = parts[0]
        targets.append(target)
    for match in HTML_IMG_RE.finditer(text):
        targets.append(match.group(1).strip())
    return targets


def is_external(target: str) -> bool:
    return bool(SCHEME_RE.match(target)) or target.startswith("#")


def check_file(path: Path) -> tuple[int, list[str]]:
    errors: list[str] = []
    text = path.read_text(encoding="utf-8")
    checked = 0
    for target in extract_targets(text):
        if not target or is_external(target):
            continue
        clean = unquote(target.split("#", 1)[0].split("?", 1)[0])
        if not clean:
            continue
        checked += 1
        resolved = Path(clean)
        if not resolved.is_absolute():
            resolved = path.parent / resolved
        if not resolved.exists():
            errors.append(f"{path}: missing local target {target!r}")
            continue
        if resolved.is_dir():
            if not any(resolved.iterdir()):
                errors.append(f"{path}: empty local directory target {target!r}")
            continue
        if not resolved.is_file():
            errors.append(f"{path}: local target is not a file: {target!r}")
            continue
        if resolved.stat().st_size <= 0:
            errors.append(f"{path}: empty local target {target!r}")
            continue
        if resolved.suffix.lower() == ".png":
            with resolved.open("rb") as handle:
                if handle.read(8) != PNG_SIGNATURE:
                    errors.append(f"{path}: not a valid PNG: {target!r}")
    return checked, errors


def check_english_russian_pair(paths: list[Path], targets_by_file: dict[Path, list[str]]) -> list[str]:
    readme = Path("README.md").resolve()
    readme_en = Path("README.en.md").resolve()
    if readme not in targets_by_file or readme_en not in targets_by_file:
        return []
    errors: list[str] = []
    if "README.en.md" not in targets_by_file[readme]:
        errors.append("README.md: missing link to README.en.md")
    if "README.md" not in targets_by_file[readme_en]:
        errors.append("README.en.md: missing link to README.md")
    return errors


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print("Usage: python3 scripts/check-readme-links.py FILE.md [FILE.md ...]", file=sys.stderr)
        return 2

    paths = [Path(arg) for arg in argv[1:]]
    missing_inputs = [p for p in paths if not p.is_file()]
    if missing_inputs:
        for path in missing_inputs:
            print(f"README LINKS FAILED: input file not found: {path}", file=sys.stderr)
        return 1

    total = 0
    errors: list[str] = []
    targets_by_file: dict[Path, list[str]] = {}
    for path in paths:
        text = path.read_text(encoding="utf-8")
        targets_by_file[path.resolve()] = [
            t for t in extract_targets(text) if t and not is_external(t)
        ]
        checked, file_errors = check_file(path)
        total += checked
        errors.extend(file_errors)

    errors.extend(check_english_russian_pair(paths, targets_by_file))
    if errors:
        for error in errors:
            print(f"README LINKS FAILED: {error}", file=sys.stderr)
        return 1
    print(f"README LINKS OK: {total} links checked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
