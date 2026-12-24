# Cargo, workspaces, профили

## Workspace

```toml
[workspace]
resolver = "3"
members = ["crates/*"]
edition = "2024"

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.85"

[workspace.lints.clippy]
all = "warn"
```

- Зависимости с одной версией — в `[workspace.dependencies]`, крейты подключают `foo.workspace = true`.
- Крейты-границы: домен без I/O и FFI; движок без Android; FFI — только адаптер.
- Feature-флаги аддитивны и не меняют поведение по умолчанию; `default-features = false` для тяжёлых крейтов в тестах/линтере.
- `Cargo.lock` коммитится для приложений; для библиотек — по договорённости (в этом проекте коммитим).
- `rust-toolchain.toml` фиксирует канал/компоненты; `cargo fetch --locked` для воспроизводимости.

## Профили

```toml
[profile.release]
lto = "thin"
codegen-units = 1
strip = "symbols"
panic = "abort"      # только для FFI-cdylib после проверки, что UniFFI ловит ошибки; иначе unwind

[profile.dev.package."*"]
opt-level = 2       # ускоряет dev-тесты кодеков
```

## Полезные команды

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `cargo test -p crate -- --ignored` — тяжёлые тесты с реальными кодеками.
- `cargo tree -d` — дубли версий; `cargo deny check` — лицензии/уязвимости (при наличии).
- `cargo ndk -t arm64-v8a -t x86_64 -o ../app/src/main/jniLibs build --release -p shrink-ffi`.
- `cargo build --timings` — где тратится время; `bloaty`/`cargo llvm-lines` — размер кода.

## Кросс-сборка Android

- Цели: `aarch64-linux-android`, `x86_64-linux-android` (опционально `armv7-linux-androideabi`).
- NDK-линкер задаётся `CARGO_TARGET_<TRIPLE>_LINKER=.../aarch64-linux-android34-clang` или автоматически через `cargo-ndk`.
- `cc`/`cmake`-крейты читают переменные окружения NDK/`CC_<triple>`; статическая линковка C-зависимостей предпочтительнее для одной `.so`.
