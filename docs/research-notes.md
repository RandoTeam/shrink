# Research notes — 2026-12-23

## Окружение разработки (проверено локально)

- `rustc 1.100.0 (0ef1bc386 2026-11-09)`, `cargo 1.100.0`; edition 2024 поддерживается.
- Установленные цели Rust: `aarch64-linux-android`, `x86_64-linux-android`, `x86_64-unknown-linux-gnu`.
- JDK: OpenJDK 21.0.13.1; Android SDK: `~/Android/Sdk`; NDK `29.0.14206865`.
- Blender 5.0.1; host FFmpeg 8.1.2 (Ubuntu) с `libsvtav1`, `libaom-av1`, `librav1e`, `libdav1d`, `libjxl`, `libwebp`, `libx265`, `libx264`, `libopus`; muxer `avif`, `webp`, `mp4`, `matroska`, `webm`; фильтры `hqdn3d`, `nlmeans`, `unsharp`, `deband`, `noise`, `ssim`, `psnr`. Host dev-заголовков FFmpeg/кодеков в `pkg-config` нет (`libavcodec`/`libjxl` не найдены) — нативные исходники собираются скриптами.
- SDK-менеджер (`~/Android/Sdk/cmdline-tools/latest/bin/sdkmanager`) видит `platforms;android-37.0`, `platforms;android-37.1`, `platforms;android-37.2`, `build-tools;37.0.0`, `system-images;android-37.0;google_apis;x86_64`; установка этих пакетов запускается скриптами. NDK 29 и системный образ API 36 уже были установлены; AVD `clickrun_api36` существует, для приёмки создаётся AVD API 37.

## Версии зависимостей (сверено с Maven/Google Maven/crates.io/GitHub на дату)

| Компонент | Версия | Источник |
|---|---|---|
| Android Gradle Plugin | 9.5.3 (stable; 9.7.0-alpha01 preview) | `dl.google.com/dl/android/maven2/com/android/tools/build/gradle/maven-metadata.xml` |
| Gradle | 9.9.4 (текущая stable) | `services.gradle.org/versions/current` |
| Kotlin | 2.5.0 | `repo1.maven.org/.../kotlin-gradle-plugin/maven-metadata.xml` |
| Compose BOM | 2026.12.00 | `dl.google.com/.../compose-bom/maven-metadata.xml` |
| Material 3 | 1.5.0 stable | `dl.google.com/.../material3/maven-metadata.xml` |
| Activity Compose | 1.13.1 | `dl.google.com/.../activity-compose/maven-metadata.xml` |
| Media3 ExoPlayer | 1.11.2 | `dl.google.com/.../media3-exoplayer/maven-metadata.xml` |
| Roborazzi | 1.82.0 | `repo1.maven.org/.../roborazzi/maven-metadata.xml` |
| UniFFI | 0.33.0 | crates.io API |
| jni crate (fallback) | 0.22.5 | crates.io API |
| image | 0.25.10 | crates.io API |
| ravif | 0.13.0 | crates.io API |
| fast_image_resize | 6.2.0 | crates.io API |
| jpegxl-rs | 0.17.0+libjxl-0.13.0 | crates.io API |
| libavif-sys | 0.18.0+libavif.1.4.2 | crates.io API |
| serde / proptest / thiserror / tokio / clap | 1.0.230 / 1.12.0 / 2.0.21 / 1.55.0 / 4.6.10 | crates.io API |
| FFmpeg | 8.x (GitHub releases; host 8.1.2) | github.com/FFmpeg/FFmpeg |
| libjxl | v0.13.0 | github.com/libjxl/libjxl/releases/latest |
| libavif | v1.4.2 | github.com/AOMediaCodec/libavif/releases/latest |
| libheif | v1.23.7 | github.com/strukturag/libheif/releases/latest |
| libultrahdr | v2.0.2 | github.com/google/libultrahdr/releases/latest |
| LibRaw | 0.22.3 | github.com/LibRaw/LibRaw/releases/latest |
| SVT-AV1 | latest release (тег не отдан анонимным GitHub API в момент проверки; фиксируется в `native/versions.lock` по имю/хешу при сборке) | github.com/SVT-AV1/SVT-AV1 |

## Android 17 (API 37)

- Platform API 37 доступен как `platforms;android-37.0`; targetSdk/compileSdk = 37. Официальные страницы: `https://developer.android.com/about/versions/17/behavior-changes-17`, `.../behavior-changes-all`, `.../features`.
- Изменения для targetSdk 37, которые затрагивают нас: `ACCESS_LOCAL_NETWORK` (нам не нужен — не объявляем); ужесточение фонового аудио (background audio hardening) — воспроизведение в фоне только через foreground service с while-in-use-возможностями или exact alarm для `USAGE_ALARM`; для сравнения видео в фоне используется только активный foreground UI.
- FGS: для длительной обработки медиа применяется тип `mediaProcessing` (API 35+ документация относит `dataSync` и `mediaProcessing` к ограничению 6 часов на 24 ч в фоне с вызовом `Service.onTimeout`); точный тип и лимиты проверяются на этапе реализации шага 32/41 по `https://developer.android.com/develop/background-work/services/fgs/timeout`. Наш сервис запускается только по явному действию пользователя, показывает прогресс и уведомление, поддерживает отмену.
- 16 КБ страницы: Google Play требует поддержку 16 КБ страниц для приложений/обновлений, нацеленных на Android 15+, с 1 ноября 2025 (продление до 31 мая 2026). NDK 27+ поддерживает flexible page sizes; проверка — `readelf`/`llvm-readelf`: все ELF LOAD-сегменты имеют align `0x4000`, и установка на 16 КБ эмуляторе/устройстве. Ссылки: `https://developer.android.com/guide/practices/page-sizes`, обзор требования — OSNews 2025-09-04.
- Права: `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO`, `READ_MEDIA_VISUAL_USER_SELECTED` (API 34+ частичный доступ), Photo Picker, SAF; удаление: `MediaStore.createTrashRequest` / `createDeleteRequest` (API 30+), системные диалоги. Изначально `MANAGE_EXTERNAL_STORAGE` не планировался из-за Play policy; решением v3 плана (дистрибуция только GitHub) все-файловый доступ добавлен как основной путь запроса, scoped-режим остаётся fallback — см. `docs/permissions.md`, ADR 0003.

## Дополнения медиа (подтверждённые факты и пробелы)

- **Ultra HDR**: JPEG с gain map по ISO 21496-1 и XMP-секцией `hdrgm`; Google `libultrahdr` v2.0.2 (Apache-2.0) умеет читать/писать. AVIF поддерживает HDR gain map (libavif v1.4.2); JPEG XL поддерживает HDR/плавающую точность и 16-бит; WebP/PNG — нет стандартного gain map.
- **Motion/Live Photo**: Google Camera Motion Photo — JPEG/HEIC с XMP `GCamera:MicroVideo=1`, `GCamera:MicroVideoOffset` и встроенным MP4; Samsung использует свои теги. Парные Live Photo (Apple) — отдельный MOV с asset identifier. Целевые форматы, не поддерживающие motion-контейнер, не могут сохранить Live Photo без смены модели; политика — `Incompatible` и явный выбор пользователя.
- **ProXDR/HDR gain map**: отдельного открытого стандарта с именем ProXDR нет; в матрице выделено дополнение `hdr_gainmap_proxdr` — обнаружение HDR gain map/метаданных (XMP/aux item) и сохранение через Ultra HDR/AVIF gain map/JXL HDR, где поддерживается; иначе явная несовместимость.
- **Видео**: HDR10/HLG — статические метаданные (color primaries/transfer/matrix, mastering display, content light level) переносятся через AV1/MP4/MKV; HDR10+ (dynamic metadata) и Dolby Vision RPU — проверяются по фактической поддержке связки FFmpeg/SVT-AV1/libaom + muxer (в host FFmpeg 8.1.2 у libsvtav1 есть опция `-dolbyvision`); при отсутствии подтверждения — `Incompatible` и блокировка при `Preserve`. 360/spherical метаданные, многодорожечное аудио, субтитры, главы, обложки — переносятся средствами контейнера (MP4/MKV) при наличии в исходнике.
- **Прогноз размера**: для target-bitrate используется формула; для CRF/качества — калибровка по микропрогонам, результат показывается диапазоном и верхней границей.

## Ограничения

- В реалистичном объёме сессии приоритет — вертикальный рабочий продукт: реальный скан/фильтры, прогноз, раскладка с зеркалированием, реальная конвертация фото (JXL/AVIF/WebP/JPEG/PNG) и видео AV1 (SVT-AV1/libaom) с прогрессом/отменой, сохранением метаданных и поддержкой дополнений там, где её можно подтвердить на устройстве. Компоненты, которые не удаётся проверить на Android (например, полный gain-map конвейер libultrahdr или HDR10+/DV), не имитируются: они честно отмечаются `Incompatible` в матрице и блокируются при `Preserve`, пока пользователь не выберет совместимый формат или явное «Убрать». Это соответствует требованию «не терять без ведома пользователя».
- `targetSdk 37` проставляется при наличии платформы; если установка `platforms;android-37.*` недоступна, сборка падает с понятной инструкцией, а не подменяет targetSdk молча.
