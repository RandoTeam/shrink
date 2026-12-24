#!/usr/bin/env bash
# Единая проверка Rust-ядра: форматирование, clippy -D warnings, все unit-тесты.
set -euo pipefail
cd "$(dirname "$0")/../core"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace "$@"
