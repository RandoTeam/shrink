# Матрица форматов

## Фото — вход

| Формат | Как декодируется | Примечание |
|---|---|---|
| JPEG (.jpg/.jpeg) | `image`/FFmpeg (Ultra HDR gain map — `shrink-native`/libultrahdr) | EXIF, ICC, XMP, ISO 21496-1/Ultra HDR/gain map, Motion Photo — детекторы; JPEG→JPEG сохраняет выбранные дополнения (шаг 13) |
| PNG / APNG | `image`/FFmpeg | альфа, 8/16-бит, анимация APNG |
| WebP (static/animated) | `image`/libwebp/FFmpeg | альфа, анимация |
| GIF | `image`/FFmpeg | анимация |
| BMP, TIFF, TGA, PNM, ICO | `image` | старые форматы |
| AVIF | `shrink-native` (libheif с AOM: probe/decode→PAM; `libavif.a` слинкован для API/gain map) + FFmpeg-путь | 8/10/12-бит, HDR; gain map и анимация AVIF не реализованы → `Incompatible` при `Preserve` (G5.3); реальный AVIF decode проверен на host и эмуляторе |
| JPEG XL (.jxl) | libjxl/FFmpeg | HDR, lossless; `probe_features` классифицирует raw codestream `FF 0A` и ISO-контейнер `JXL ` как `format="jxl"`, `decodable=true`; gain map и анимация JXL не реализованы → `Incompatible` при `Preserve` |
| HEIC/HEIF | `shrink-native` (libheif + libde265: probe/decode→PAM, только HEVC-decode; HEVC-энкодер не подключён) + FFmpeg-путь | реальная HEIC-фикстура — ручной чек-лист (`SHRINK_HEIC_FIXTURE`), авто-тесты — отрицательные/типизированные ошибки; HDR gain map, Live Photo |
| RAW (DNG/CR2/NEF/ARW и др.) | `shrink-native` (LibRaw 0.22.3: probe/decode→PAM, без USE_JPEG) → FFmpeg-конвейер; `libraw.a`/`libraw_r.a` слинкованы | реальная RAW-фикстура — ручной чек-лист (`SHRINK_RAW_FIXTURE`); до подключения реального файла — типизированная ошибка на битом входе |

## Фото — выход

| Выход | Кодек/контейнер | Качество | Альфа | HDR/gain map | Метаданные ICC/EXIF/XMP | Анимация |
|---|---|---|---|---|---|---|
| JPEG XL `.jxl` | libjxl | lossless (distance 0), lossy distance, effort 1–9 | да | HDR/16-bit/float — по поддержке libjxl; сохранение gain map из Ultra HDR JPEG не реализовано → `Incompatible` при `Preserve` | JPEG→JXL через FFmpeg + post-probe метаданных; `probe_features` возвращает `format="jxl"` | анимация JXL не реализована → `Incompatible` при `Preserve` (при `Remove` берётся первый кадр) |
| AVIF `.avif` | AV1 (libaom/SVT-AV1) + avif muxer | quality/distance/CRF | да | HDR10/HLG; gain map (libavif) не подключён к сохранению → `Incompatible` при `Preserve` | копирование FFmpeg + post-probe; `probe_features` — `format="avif"` | анимация AVIF не реализована → `Incompatible` при `Preserve` (`-frames:v 1` для статики/Remove) |
| WebP `.webp` | libwebp | quality 0–100, lossless | да | нет | FFmpeg + post-probe (ICCP/EXIF/XMP-чанки) | да: GIF/APNG→WebP (ANMF), `Remove` анимации → `-frames:v 1` |
| HEIC `.heic` | libheif + совместимый энкодер: окончательное решение шага 11.2 — `Unsupported` (x265 GPL запрещён, совместимый HEVC-энкодер не подключался; libheif собран с AOM и libde265 для decode/AV1, но HEIC-encode недоступен) | — | — | — | — | — |
| JPEG `.jpg` | FFmpeg/система | quality | нет (фон); `Remove` альфы | реализовано: Ultra HDR/ProXDR gain map JPEG→JPEG через libultrahdr (base+gainmap, ресайз) | реализовано: ICC/EXIF/XMP/GPS по политике (APP-rewrite; GPS-тег вырезается из IFD0) | нет; `Remove` анимации → первый кадр |
| PNG `.png` | FFmpeg/`image` | lossless | да | 16-бит, но не gain map | ограниченно (FFmpeg + post-probe по `iCCP`/`eXIf`/XMP) | APNG: `apng`-энкодер при `Preserve`, статичный `png` при `Remove` |

Несовместимые комбинации (Motion Photo/Ultra HDR gain map → не-JPEG, анимация → AVIF/JXL/HEIC/JPEG, альфа → JPEG и т.п.) возвращают `FeatureCompat::Incompatible` и блокируются при `Preserve` (`invalid_settings` в FFI), а не теряются тихо. После конвертации post-probe (`verify_feature_plan`) подтверждает каждое `Preserve`/`Remove` (ошибка `verification`); защитные проверки `ensure_supported_features` дополнительно возвращают типизированный `Unsupported` для несовместимых сочетаний вроде удаления XMP при сохранении gain map; см. `docs/features.md`.

## Видео — вход

Все контейнеры/кодеки, декодируемые собранным FFmpeg: MP4/MOV/M4V, MKV/WebM, AVI, MPEG-TS/M2TS/MTS, 3GP/3G2, FLV, OGG, WMV/ASF (по наличию декодеров), а также отдельные дорожки. AV1-вход — libdav1d/native, HEVC/VP9/H.264/MPEG-2 — встроенные декодеры FFmpeg.

## Видео — выход

| Выход | Видео-кодек | Контейнеры | 10-бит | Аудио | Дополнения |
|---|---|---|---|---|---|
| AV1 (основной) | SVT-AV1 (`-preset 0..13`, `-crf`, target bitrate, `-svtav1-params key=value`) | MP4, MKV, WebM | `yuv420p10le` | copy / Opus (`libopus` v1.6.1) / AAC; multi-track | HDR10/HLG, цветовые/мастер-метаданные; HDR10+/DV только при подтверждённой поддержке; 360, субтитры, главы, обложки — по контейнеру |
| AV1 (резерв) | libaom-av1 (в Android-FFmpeg подключён с шага 11) | MP4, MKV, WebM | да | то же | то же |

Пост-проверка видео-результата (`shrink-video/src/verify.rs`, шаг 15; шаг 16 расширил её feature-планом): `ffprobe` JSON (`resolve_ffprobe` ищет `ffprobe`/`libffprobe.so` рядом с ffmpeg, учитывает `SHRINK_FFPROBE`) подтверждает кодек `av1`, ожидаемый `pix_fmt` (`yuv420p`/`yuv420p10le`), разрешение (сохранено без ресайза или вписывается в цель), ненулевое число кадров (`-count_packets`), длительность (±max(0.5 с, 5%)), аудио (copy сохраняет кодеки/число дорожек с учётом `MultiAudioTracks Remove`, Opus/AAC — всем дорожкам), субтитры/главы/обложки по политикам, цветовые теги (`color_range/space/transfer/primaries`) и контейнер; ошибка — `VideoError::Verification` → FFI `verification`. Шаг 16: детекция и сохранение HDR10/HLG/mastering, HDR10+/DV (блокировка Preserve), 360/spherical, spatial audio (Copy Preserve / Remove downmix), multi-audio, субтитров, глав, обложек; `scripts/test-video-features.sh` и `scripts/test-video-matrix.sh` (фикстуры sharp/grain/animation/dark, HDR10, 360, spatial, multi-track, cover, MP4/MKV/WebM, SVT-AV1/libaom, pause/resume, cancel; тyped `Unsupported` для HDR→SDR, MKV 360 Remove, MKV cover Preserve, Copy+spatial Remove).

Параметры и пороги качества зафиксированы в `docs/quality-presets.md`, `scripts/quality-bench.toml`, `core/crates/shrink-core/src/quality.rs`; актуальный отчёт — `docs/quality-report.md` (генерируется `scripts/quality-bench.sh`).

## Статус нативных библиотек (шаг 11, 2026-12-23)

- `native/scripts/build-android.sh` собирает Android-FFmpeg (`arm64-v8a`, `x86_64`) с `--enable-libaom --enable-libopus` (плюс `libsvtav1`, `libwebp`, `libjxl`), `--disable-gpl --disable-nonfree`; на эмуляторе API 37 подтверждены `libaom-av1` + AVIF-кодирование (`codec_name=av1`) и `libopus` + Opus-кодирование (`codec_name=opus`).
- Статические библиотеки `libde265`, `libheif` (libde265 + AOM decode/encode, без GPL-энкодеров), `libavif`, `libjpeg-turbo`, `libultrahdr`, `LibRaw` собраны для host и обеих Android-ABI (`native/scripts/build-image-libs.sh` → `native/prebuilt/android/<abi>/image-libs`, `native/host/image-libs`) и слинкованы в Rust-крейт `shrink-native` (шаг 12.1): `build.rs` подключает их к host-тестам и Android `libshrink_ffi.so`; `CoreSmokeTest.nativeImageLibsLinked` на эмуляторе вызывает C API (версии libheif/libde265/libavif/LibRaw/libaom, создание энкодера libultrahdr). С шага 12.2 (частично): `native_image_probe`/`native_image_decode_to_pam` — AVIF/HEIC/HEIF (libheif) и RAW (LibRaw) декодируются в PAM; JPEG probe — `is_uhdr_image` (libultrahdr). С шага 13 (частично): `ultrahdr_extract`/`ultrahdr_encode_jpeg` (libultrahdr decoder probe + encoder) сохраняют Ultra HDR/ProXDR gain map в JPEG→JPEG (base/gainmap перекодируются FFmpeg), детекция дополнений и APP-rewrite метаданных работают в `shrink-image`; реальные HEIC/RAW фикстуры — ручной чек-лист. Gain map/анимации AVIF/JXL и Motion Photo HEIC не реализованы и с G5.3 честно помечены `Incompatible` в матрице (блокировка при `Preserve`); HEIC-энкодирование `Unsupported`.
- HEIC-кодирование окончательно `Unsupported` (шаг 11.2): совместимый не-GPL HEVC-энкодер не подключён (x265 запрещён как GPL); типизированная ошибка в `shrink-image`, README/UI/docs не обещают HEIC-выход. `libopus` v1.6.1 подключён (шаг 11.1).

## Совместимость дополнений

Полная таблица `FeatureId × выход` — в `core/crates/shrink-core/src/compat.rs`, документально — в [docs/features.md](features.md) и [docs/adr/0005-media-features.md](adr/0005-media-features.md).
