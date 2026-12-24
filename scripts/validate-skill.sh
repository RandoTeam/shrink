#!/usr/bin/env bash
# Валидатор OpenCode-скилла rust: frontmatter, references, непустые файлы,
# компилируемые примеры не требуются; проверяет структуру и лимиты.
set -euo pipefail

ROOT="${1:-.opencode/skills/rust}"
DIR="$ROOT"
SKILL="$DIR/SKILL.md"

fail() { echo "FAIL: $*" >&2; exit 1; }

[ -s "$SKILL" ] || fail "нет $SKILL"
first=$(head -1 "$SKILL")
[ "$first" = "---" ] || fail "frontmatter должен начинаться с ---"
rg -q '^name: rust$' "$SKILL" || fail "frontmatter: name: rust"
rg -q '^description: .{40,}' "$SKILL" || fail "frontmatter: description слишком короткое"

# Все *.md из references должны существовать, быть непустыми и упомянутыми в SKILL.md
count=$(find "$DIR/references" -maxdepth 1 -name '*.md' -type f | wc -l)
[ "$count" -ge 9 ] || fail "ожидается >= 9 references, найдено $count"
for f in "$DIR/references"/*.md; do
  [ -s "$f" ] || fail "пустой reference: $f"
  chars=$(wc -c < "$f")
  [ "$chars" -ge 400 ] || fail "слишком короткий reference ($chars байт): $f"
  base=$(basename "$f")
  rg -qF "references/$base" "$SKILL" || fail "reference $base не упомянут в SKILL.md"
  rg -q '^# ' "$f" || fail "reference без заголовка: $f"
done

# Проверка ссылок в SKILL.md на существующие файлы references/
for ref in $(rg -o 'references/[A-Za-z0-9._-]+\.md' "$SKILL" | sort -u); do
  [ -s "$DIR/$ref" ] || fail "битая ссылка: $ref"
done

chars=$(wc -c < "$SKILL")
[ "$chars" -ge 1200 ] || fail "SKILL.md слишком короткий"

echo "PASS: rust skill ($count references, SKILL.md $chars байт)"
