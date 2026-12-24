#!/usr/bin/env bash
# Проверяет наличие и непустоту обязательной документации проекта.
set -euo pipefail
files=(
  README.md ROADMAP.md CHANGELOG.md AGENTS.md .gitignore
  docs/pipeline.md docs/verification.md docs/format-matrix.md docs/features.md
  docs/output-layout.md docs/permissions.md docs/design-system.md docs/licenses.md
  docs/ffi-contract.md docs/quality-presets.md docs/quality-report.md
  docs/size-estimation.md docs/power-modes.md docs/pause-resume.md
  docs/thermal-policy.md docs/soc-profiles.md docs/smart-flow.md
  docs/device-checklist.md docs/research-notes.md
  docs/notifications.md docs/android17-compliance.md docs/resource-hygiene.md
)
for f in "${files[@]}"; do
  if [ ! -s "$f" ]; then echo "MISSING/EMPTY: $f" >&2; exit 1; fi
  chars=$(wc -c < "$f")
  if [ "$chars" -lt 120 ]; then echo "TOO SHORT ($chars): $f" >&2; exit 1; fi
done
n=$(find docs/adr -maxdepth 1 -name '*.md' -type f | wc -l)
if [ "$n" -lt 5 ]; then echo "ADR < 5: $n" >&2; exit 1; fi
if ! test -s .opencode/plans/2026-12-23-shrink-android-media-converter.md; then
  echo "MISSING plan" >&2; exit 1
fi
if ! rg -q '^status: approved$' .opencode/plans/2026-12-23-shrink-android-media-converter.md; then
  echo "PLAN not approved" >&2; exit 1
fi
echo "Docs OK (${#files[@]} files, $n ADR)"
