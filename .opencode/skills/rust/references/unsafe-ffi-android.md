# Unsafe, FFI, Android 16 КБ

## Принципы

- `unsafe` не отключает borrow checker; он разрешает 5 сверхспособностей (raw pointers, `extern`, `static mut`, `union`, небезопасные трейты/методы).
- Каждый `unsafe`-блок: комментарий `// SAFETY:` с условиями, которые обязаны быть доказаны.
- Предпочитайте безопасные обёртки-крейты (`nix`/`rustix`, `jni`, UniFFI) ручному FFI, если они покрывают задачу.

## extern "C"

```rust
#[repr(C)]
pub struct MediaInfo { pub width: u32, pub height: u32 }

/// # Safety
/// `ptr` должен указывать на валидную `MediaInfo` в течение вызова.
pub unsafe extern "C" fn probe(ptr: *const MediaInfo) -> u32 {
    if ptr.is_null() { return 0; }
    // SAFETY: проверено выше, структура передана вызывающей стороной.
    let info = unsafe { &*ptr };
    info.width.saturating_mul(info.height)
}
```

- Через `extern "C"` не выпускайте панику: `std::panic::catch_unwind` или UniFFI.
- Строки C: `CString`/`CStr`; проверяйте NUL, не возвращайте указатель на локальный `String`.
- Владелец памяти должен быть явно определён (кто выделяет/освобождает); RAII-обёртки вокруг C-хэндлов.
- Проверяйте коды возврата и `errno`; частичные данные при ошибке отбрасывайте/чистите.

## UniFFI vs JNI

- UniFFI: типизированные Kotlin-биндинги, easier callback interfaces; на Android тянет JNA (`libjnidispatch.so`), проверяйте 16 КБ-выравнивание и загрузку на устройстве.
- JNI crate 0.22: без JNA, больше ручного кода; для узкого контракта (JSON-строки/байты) может быть надёжнее на новых версиях Android.
- Колбэки из Rust в Kotlin выполняйте на фоновом потоке; UI обновляйте через main/Flow.

## Android NDK и 16 КБ страницы

- NDK 27+; `-Wl,-z,max-page-size=16384` при линковке; проверка: `readelf -lW libfoo.so` → все `LOAD` c `Align 0x4000` (или `2**14`).
- `cargo ndk -t arm64-v8a -t x86_64 -o jniLibs build --release`; `rustup target add aarch64-linux-android x86_64-linux-android`.
- Не исполняйте бинарники из app-home (W^X с Android 10); для CLI-инструментов — либо in-process библиотеки, либо проверенный путь через `nativeLibraryDir` (только после smoke-теста на целевом API).
- Проверяйте лицензии C-библиотек и не смешивайте GPL без явного решения.
