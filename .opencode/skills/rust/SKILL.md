---
name: rust
description: "Deep Rust guide for production and Android work: ownership, borrowing, lifetimes, traits, error design, async, unsafe/FFI, Cargo workspaces, testing, clippy, performance and media pipelines. Use when writing, reviewing, debugging or designing Rust code, cross-compiling to Android, or explaining why the borrow checker/cargo/clippy rejects code."
---

# Rust — глубокое практическое руководство

## Когда применять

- Проектирование Rust-крейтов, API, трейтов, ошибок, конкурентности, FFI/UniFFI/JNI.
- Отладка ошибок borrow checker, lifetimes, Send/Sync, async, panic, UB в `unsafe`.
- Сборка под Android NDK, Cargo workspaces, тесты/clippy/бенчмарки, оптимизация.
- Работа с медиа-кодеками и внешними C-библиотеками через FFI.

Не применять для общих вопросов по C++/Kotlin и для простых однострочных правок, где достаточно компилятора.

## Рабочий процесс

1. **Сначала модель владения данными.** Для каждого значения ответьте: кто владеет, сколько живёт, кто мутирует, пересекаются ли заимствования. Ошибки borrow checker почти всегда — ошибка модели данных, а не синтаксиса.
2. **Типы-инварианты.** Ограничивайте допустимые состояния типами (newtype, enum, private поля, `NonZeroU32`, пути `ValidPath`), а не комментариями.
3. **Ошибки — часть контракта.** Библиотеки: `thiserror` + типизированные enum; приложение/CLI: `anyhow`/свой контекст. Не `unwrap()` на пользовательских данных и I/O.
4. **Границы `unsafe`.** Минимальная область, `// SAFETY:` с инвариантами, тесты под Miri, где применимо.
5. **Проверка фактами.** После изменения: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; для FFI — ещё интеграционные тесты на целевом устройстве/эмуляторе.

## Маршрутизация по references

| Вопрос | Файл |
|---|---|
| Владение, `&`, `&mut`, `Cow`, `Pin`, borrow checker | [ownership-borrowing.md](references/ownership-borrowing.md) |
| Трейты, generics, `impl Trait`, `dyn`, lifetimes, variance | [traits-generics-lifetimes.md](references/traits-generics-lifetimes.md) |
| `Result`/`Option`, thiserror/anyhow, границы ошибок | [errors-idioms.md](references/errors-idioms.md) |
| async/await, tokio, каналы, отмена, потоки, Send/Sync | [async-concurrency.md](references/async-concurrency.md) |
| `unsafe`, `extern "C"`, UniFFI/JNI, Android 16 КБ, UB | [unsafe-ffi-android.md](references/unsafe-ffi-android.md) |
| Cargo workspaces, features, профили, зависимости, кросс-сборка | [cargo-workspaces-profiling.md](references/cargo-workspaces-profiling.md) |
| Unit/integration/property-тесты, clippy, coverage | [testing-clippy.md](references/testing-clippy.md) |
| Аллокации, итераторы, zero-copy, SIMD, бенчмарки | [performance-idioms.md](references/performance-idioms.md) |
| Медиа-пайплайны, ProcessBuilder/ffmpeg, FFmpeg-паттерны | [android-media-ffi.md](references/android-media-ffi.md) |

## Золотые правила

- Клонируйте осознанно: `clone()` в горячем цикле — сигнал пересмотреть владение; `Rc<RefCell<T>>` — сигнал пересмотреть архитектуру.
- Не боритесь с borrow checker через `unsafe`; сначала попробуйте индексы/идентификаторы, разбиение структуры, `split_at_mut`, `take`.
- Публичный API проектируйте так, чтобы вызывающий не мог нарушить инвариант; `pub` поля — только для простых данных.
- Для long-running работ — кооперативная отмена (`CancellationToken`/`AtomicBool`), никогда не полагайтесь на убийство потока.
- Не блокируйте async-рантайм синхронными вызовами; CPU-тяжёлое — в `spawn_blocking`/отдельный пул.
- Все внешние процессы и FFI-вызовы валидируйте: длина, кодировка, коды ошибок, частичные записи, утечки ресурсов (RAII).
- Документируйте `# Safety`, `# Errors`, `# Panics` у публичных функций.
- В тестах фиксируйте регрессии: каждый исправленный баг получает тест.

## Антипаттерны

- `unwrap()/expect()` в библиотечном коде на внешних данных.
- Смешивать бизнес-логику и FFI-обвязку в одном крейте.
- `async fn` в trait без необходимости (в 2024 edition есть RPITIT/`async fn` в trait, но следите за `Send`-границами).
- `unsafe` без `// SAFETY:` и без теста.
- Игнорировать `clippy -D warnings` или отключать lint вместо исправления причины.
- Держать `Mutex` через `.await`.
- Магические `static mut`; используйте `OnceLock`, `LazyLock`, атомики.

## Быстрая диагностика ошибок

- `E0502`/`E0499` — одновременно активны `&` и `&mut`; сузьте область или перестройте владение.
- `E0597`/`E0515` — ссылка переживает владельца; верните owned-значение или поменяйте сигнатуру.
- `E0277` (`Send`/`Sync`) — передача не-Send между потоками/через `.await`; перестройте границу.
- `E0382` — use after move; заимствование, `clone` осознанно или `Option::take`.
- `E0119` — конфликт реализаций трейта; newtype или локальный трейт.
