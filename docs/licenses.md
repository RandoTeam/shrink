# Лицензии и происхождение компонентов

## Лицензия исходного кода проекта

Исходный код Shrink распространяется по лицензии MIT — файл [LICENSE](../LICENSE),
`Copyright (c) 2026 RandoTeam`. Сторонние компоненты ниже сохраняют собственные
лицензии (LGPL/BSD/Apache и другие) и обязательства из раздела «Обязательства»;
MIT-лицензия исходного кода проекта не заменяет и не ослабляет их условия.
FFmpeg по-прежнему собирается без GPL-флагов.

Проект использует только LGPL/BSD/Apache-совместимые компоненты; Android-сборка FFmpeg
идёт с `--disable-gpl --disable-nonfree` (без x264/x265 и других GPL-частей). Точные
версии, URL и sha256 закреплены в `native/versions.lock`; сборочные скрипты —
`native/scripts/{fetch,build-host,build-android,build-image-libs}.sh`.

| Компонент | Версия (lock) | Лицензия | Сборка и где используется |
|---|---|---|---|
| FFmpeg | n8.1.2 | LGPL-2.1+ (сборка без GPL) | Android: `build-android.sh` (`--disable-gpl --disable-nonfree`, `--enable-libsvtav1 --enable-libaom --enable-libwebp --enable-libjxl`), бинарники `libffmpeg.so`/`libffprobe.so` в `app/src/main/jniLibs`. Host: системный ffmpeg 8.1.2 (Ubuntu) через симлинк в `native/host/bin` — только тестовый инструмент, в поставку не входит |
| SVT-AV1 | v3.1.2 | BSD-3-Clause | Android static → FFmpeg `libsvtav1` (основной AV1-энкодер) |
| libaom | v3.15.3 | BSD-2-Clause | Android static → FFmpeg `libaom-av1` (AVIF-кодирование и резервный AV1; собирается с шага 11). Host проверяется в системном ffmpeg |
| libwebp | v1.6.0 | BSD-3-Clause | Android static → FFmpeg `libwebp` |
| JPEG XL (libjxl, с сабмодулями) | v0.13.0 (commit `5a7da834…`) | BSD-3-Clause | Android static → FFmpeg `libjxl` |
| libjpeg-turbo | 2.1.5.1 (в `native/src/libjxl/third_party/libjpeg-turbo`) | IJG / BSD-3-Clause | Статическая зависимость libultrahdr/libavif (собирается `build-image-libs.sh`); SIMD отключён (нет nasm) |
| libde265 | v1.0.16 | LGPL-3.0 | Статический HEVC-декодер для libheif (`image-libs`, host+Android) |
| libheif | v1.23.7 | LGPL-3.0 | Статическая библиотека с libde265 (HEVC-decode) и AOM (AV1 decode/encode); GPL-энкодеры (x265 и др.) отключены → HEVC/HEIC-кодирование не поддерживается (`Unsupported`) |
| libavif | v1.4.2 | BSD-2-Clause | Статическая библиотека с кодеком AOM (`image-libs`, host+Android) |
| libultrahdr | v2.0.2 | Apache-2.0 | Статическая библиотека + `ultrahdr_api.h` (JPEG из libjpeg-turbo; `image-libs`, host+Android) |
| LibRaw | 0.22.3 | LGPL-2.1 / CDDL-1.0 | Статические `libraw.a` и `libraw_r.a` (ручная сборка без autotools, без USE_JPEG; `image-libs`, host+Android) |
| libopus | v1.6.1 | BSD-3-Clause | Android static → FFmpeg `libopus` (кодирование Opus-аудио; подключён на шаге 11.1, проверено на эмуляторе: `-c:a libopus` → `codec_name=opus`) |
| Rust-крейты (serde, thiserror, image, ravif, fast_image_resize и др.) | по `core/Cargo.lock` | MIT / Apache-2.0 / BSD | `core/` |
| UniFFI / JNA | UniFFI 0.33.0 / JNA 5.19.1 | MPL-2.0 / LGPL-2.1+ / Apache-2.0 | Kotlin↔Rust мост, Android |
| Kotlin/Jetpack Compose/AndroidX/Material 3/Media3 1.11.2/Coil 3.7.0/Room 2.8.5 | `gradle/libs.versions.toml` | Apache-2.0 | `app/` (Media3 — воспроизведение/сравнение, Coil — миниатюры, Room — история/кэш дополнений; настройки — SharedPreferences приложения; сетевых вызовов нет) |
| Roborazzi 1.83.0 / Robolectric 4.18.1 / KSP 2.3.16 | `gradle/libs.versions.toml` | Apache-2.0 / MIT (Robolectric) | unit/Roborazzi-тесты, Room KSP-генерация; в APK Robolectric/Roborazzi не входят |

## Статус сборки нативных компонентов (шаг 11)

- `native/scripts/build-android.sh` собирает для `arm64-v8a` и `x86_64`: libwebp, SVT-AV1,
  libjxl, **libaom**, **libopus** (v1.6.1) и FFmpeg (`--disable-gpl --disable-nonfree`); `libaom-av1` проверен на
  эмуляторе API 37 реальной конвертацией AVIF, `libopus` — кодированием Opus-аудио
  (`codec_name=opus`). Все ELF проходят `scripts/check-16kb.sh` (LOAD align `0x4000`).
- `native/scripts/build-image-libs.sh` собирает статические библиотеки из закреплённых
  исходников для host и обеих Android-ABI: `libde265.a`, `libheif.a` (libde265 + AOM
  decoder/encoder, без GPL-энкодеров), `libavif.a` (AOM), `libjpeg.a`, `libuhdr.a`,
  `libraw.a`/`libraw_r.a`. Результаты: `native/prebuilt/android/<abi>/image-libs` и
  `native/host/image-libs`. С шага 12.1 они **слинкованы** в Rust-крейт `shrink-native`
  (`build.rs`: host-тесты и Android-cdylib `libshrink_ffi.so`, 7,6 МБ arm64 / 12 МБ x86_64;
  `NEEDED libc++_shared.so`; `CoreSmokeTest.nativeImageLibsLinked` на эмуляторе API 37
  вызывает C API и подтверждает версии libheif 1.23.7, libde265 1.0.16, libavif 1.4.2,
  LibRaw 0.22.3, libaom 3.15.3 и создание/освобождение энкодера libultrahdr). С шага
  12.2 (частично) `native_image_probe`/`native_image_decode_to_pam` декодируют
  AVIF/HEIC/HEIF (libheif+AOM/libde265) и RAW (LibRaw) в PAM для FFmpeg-конвейера;
  `CoreSmokeTest.nativeImageProbeAndDecode` на эмуляторе декодирует реальный AVIF 64×48
  и проверяет типизированную ошибку на битом HEIC; реальные HEIC/RAW фикстуры —
  ручной чек-лист (`SHRINK_HEIC_FIXTURE`/`SHRINK_RAW_FIXTURE`). С шага 13 (частично)
  `shrink-native::ultrahdr_extract`/`ultrahdr_encode_jpeg` (libultrahdr decoder probe +
  encoder) сохраняют Ultra HDR/ProXDR gain map в JPEG→JPEG (base/gainmap перекодируются
  FFmpeg, ресайз согласован); `shrink-image::convert_photo` детектирует дополнения и
  проверяет результат post-probe. Сохранение gain map в AVIF (libavif)/JXL, probe
  дополнений HEIF/AVIF/RAW и сохранение дополнений видео — шаги 13/29/15; до этого
  фото-конвейер использует FFmpeg CLI, а нереализованные пары возвращают
  типизированный `Unsupported`.
- HEIC-кодирование окончательно помечено `Unsupported` (шаг 11.2): совместимый не-GPL
  HEVC-энкодер не подключался (x265 — GPL запрещён); `shrink-image` возвращает типизированную
  ошибку, README/Goal/docs не обещают HEIC-выход. `libopus` подключён (шаг 11.1).

## Обязательства

- При поставке нативных библиотек: сопроводить текст LGPL-лицензий и уведомление об изменённых исходниках (если патчились), обеспечить возможность замены LGPL-библиотек (динамическая линковка или письменное предложение исходников).
- Экран «Лицензии» приложения показывает этот перечень; обновляется вместе с `native/versions.lock`.
- Запрещено включать компоненты с GPL/AGPL без отдельного решения и пересмотра лицензии всего приложения. Системный host-FFmpeg (Ubuntu) с GPL-кодеками используется только как тестовый инструмент и не входит в поставку.
