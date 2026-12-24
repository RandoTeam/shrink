# ADR 0001 — Стек приложения

Статус: принято (2026-12-23)

## Решение

- **UI:** Kotlin 2.5.x + Jetpack Compose (BOM 2026.12.00) + Material 3 1.5.0 Expressive; Navigation Compose, Lifecycle/ViewModel, Coil, Room, Media3 1.11.2 (DataStore не используется: настройки — SharedPreferences), Roborazzi 1.82.0 + Robolectric для JVM-скриншотов.
- **Ядро:** Rust 1.100 / edition 2024, Cargo workspace: `shrink-core` (модель, фильтры, пресеты, дополнения, совместимость), `shrink-estimate` (прогноз и preflight), `shrink-pipeline` (задания, раскладка, публикация, политика удаления), `shrink-image` (фото), `shrink-video` (AV1-видео), `shrink-ffi` (UniFFI), `shrink-cli`, `xtask`.
- **Сборка:** Gradle 9.9.4, AGP 9.5.3, compileSdk/targetSdk 37, minSdk 34, JDK 21. Нативный код — NDK 29.0.14206865; ABI `arm64-v8a` и `x86_64`.
- **Язык документации:** русский; идентификаторы кода и контракты — английские.

## Почему

Kotlin/Compose даёт нативный Material 3 Expressive, корректную работу с правами, MediaStore, SAF, уведомлениями и доступностью Android 17. Rust отвечает за детерминированные расчёты, фильтрацию, планирование, раскладку, прогноз и конвертацию. UI не содержит бизнес-правил, которые должны проверяться в Rust-ядра.
