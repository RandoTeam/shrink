# Дополнения медиа — перечень, детекторы, сохранение

Любое дополнение имеет политику: `Preserve` (по умолчанию) или `Remove` (только явный выбор пользователя). Совместимость с выходом: `Lossless`, `Convertible`, `Incompatible`. Если файл содержит дополнение, а выход `Incompatible`, при `Preserve` конвертация файла блокируется; UI объясняет причину и предлагает совместимый формат/контейнер, «Убрать» или исключить файлы.

## Фото

| FeatureId | Что означает | Детектор (probe) | Где сохраняется |
|---|---|---|---|
| `motion_photo` | Motion Photo / Live Photo (встроенное видео, парный компаньон) | XMP `GCamera:MicroVideo`/`MotionPhoto`/`MicroVideoOffset`, MPF, встроенный MP4 после EOI (`jpeg_main_end`/`motion_trailer`) | реализовано: JPEG→JPEG (встроенный MP4 после EOI + XMP); HEIC/парные компаньоны не реализованы; все не-JPEG выходы — `Incompatible` (G5.3) |
| `ultra_hdr_gainmap` | Ultra HDR JPEG/HEIF с gain map (ISO 21496-1) | XMP `hdrgm`/`HDRGainMap`/`hdr-gain-map`, APP2 `urn:iso:std:iso:ts:21496`, `is_uhdr_image` (libultrahdr) | реализовано: JPEG→JPEG через libultrahdr (base+gainmap+metadata, перекодирование/ресайз); AVIF/JXL/HEIC gain map не реализованы → `Incompatible` при `Preserve` (G5.3) |
| `hdr_gainmap_proxdr` | ProXDR / иные HDR gain-map метаданные | XMP `ProXDR`/gain-map маркеры + libultrahdr probe | JPEG→JPEG тем же libultrahdr-путём (XMP сохраняется/удаляется по политике); AVIF/JXL/HEIC — `Incompatible` (G5.3) |
| `icc_profile` | Цветовой профиль | APP2 ICC / PNG `iCCP` / WebP `ICCP`/VP8X | JPEG→JPEG: перенос/удаление APP2 rewrite; прочие выходы — FFmpeg + post-probe |
| `exif_xmp` | EXIF/XMP/IPTC метаданные | APP1/PNG `eXIf`+XMP-чанки/WebP `EXIF`/`XMP ` | JPEG→JPEG: APP1/APP13 rewrite; GPS-тег вырезается из IFD0; прочие выходы — post-probe |
| `gps_location` | Геолокация в метаданных | EXIF GPSInfo (тег `0x8825` в IFD0, little/big-endian TIFF) | удаляется при `Remove`/`strip_gps` (тег удаляется, остальные EXIF сохраняются), иначе копируется |
| `animated_image` | Несколько кадров (GIF/APNG/WebP/AVIF/HEIC/JXL) | счётчик кадров GIF `0x2C`, PNG `acTL`/`fcTL`, WebP `ANMF`/VP8X | GIF/APNG(PNG)/WebP (GIF↔WebP, APNG→APNG/WebP); AVIF/JXL/HEIC-анимация не реализована → `Incompatible` при `Preserve`, `Remove` → первый кадр (G5.3) |
| `alpha_channel` | Прозрачность | PNG IHDR/tRNS, WebP ALPH/VP8X, GIF GCE transparent | WebP/PNG/APNG и др. через FFmpeg + post-probe; JPEG — `Incompatible` (блокировка при `Preserve`) или `Remove` |

## Видео

| FeatureId | Что означает | Детектор (probe) | Где сохраняется |
|---|---|---|---|
| `hdr10`, `hlg` | HDR10 / HLG | color primaries/transfer/matrix, mastering display, CLL | 10-бит AV1 + метаданные контейнера |
| `color_tags_mastering` | Цветовые теги и mastering/CLL метаданные | side data/контейнер | MP4/MKV/WebM по поддержке |
| `hdr10_plus` | HDR10+ dynamic metadata | HEVC/AV1 SEI/метаданные | только при подтверждённой поддержке тракта энкод+муксер; иначе `Incompatible` |
| `dolby_vision` | Dolby Vision RPU/конфиг | DOVI config/RPU | только при подтверждённой поддержке (например, SVT-AV1 `-dolbyvision` + mp4); иначе `Incompatible` |
| `spherical_360` | 360/spherical метаданные | spherical side data/метаданные | MP4/MKV |
| `spatial_audio` | Пространственный/immersive звук | кодек/метаданные дорожки | только совместимый контейнер/кодек, иначе `Incompatible` |
| `multi_audio_tracks` | Несколько аудиодорожек | число аудиопотоков > 1 | MP4/MKV, `-map 0:a?` |
| `subtitles` | Субтитры | потоки субтитров | MKV/MP4 по поддержке кодека |
| `chapters` | Главы | chapter metadata | MP4/MKV |
| `cover_art` | Обложка/вложенные изображения | attached picture/video stream | MKV/MP4 |

### Шаг 16: сохранение дополнений видео (реализовано)

`shrink-video/src/{features,hdr,spherical,metadata_preserve,verify}.rs` + `build_video_args_planned`/`spawn_video`: ffprobe-сводка (`VideoProbe`: потоки/индексы, `disposition.attached_pic`, `channels`/`channel_layout`, `side_data_list`, color tags, chapters, duration, кадры) → `detect_video_features` → `plan_video` (`resolve_video_features`, `Incompatible + Preserve` → `VideoError::FeatureBlocked` → FFI `invalid_settings`) → `validate_capabilities` (typed `VideoError::Unsupported` → FFI `unsupported`) → `append_mapping_args`/`append_stream_overrides` (маппинг `0:V:0`, аудио/субтитры/главы/обложка, `-ac 2`, `-strict unofficial`, явные `-color_primaries/-color_trc/-colorspace/-color_range`, `-c:v:N copy`/`-disposition:v:N attached_pic`) → FFmpeg → post-probe `verify_video_output` (ffprobe `av1`, `pix_fmt`, разрешение, кадры, длительность, аудио-дорожки/кодеки, субтитры/главы, обложки, цветовые теги, контейнер + `detect_video_features`/`verify_plan_output`: `Preserved` присутствует, `Removed` отсутствует; ошибка `VideoError::Verification` → `verification`).

- **HDR10/HLG** — детекция по `color_transfer` (`smpte2084`/`arib-std-b67`) + явные цветовые аргументы на выходе; Preserve требует 10-бит (`yuv420p10le`), 8-бит + Preserve → `FeatureBlocked`; удаление HDR/mastering без HDR→SDR tone-mapping → typed `Unsupported`.
- **HDR10+/DV** — детекция по side data (`HDR10+ Dynamic Metadata (SMPTE 2094-40)`, `DOVI configuration record`); Preserve всегда `Incompatible` → `FeatureBlocked`; Remove — политика плана разрешена, реальное удаление из битстрима проверяется ручным чек-листом на реальных файлах.
- **360/spherical** — MP4 (`sv3d`) Preserve с `-strict unofficial`, Remove без strict (снимает projection); MKV/WebM Preserve (muxer сохраняет Projection), удаление в MKV/WebM → typed `Unsupported`.
- **Spatial audio** — многоканальность (`channels > 2`/5.1/7.1/3.1): Preserve только audio `Copy` и не WebM; Remove с Opus/AAC делает downmix `-ac 2`; Copy + Remove → typed `Unsupported`.
- **Multi-audio/субтитры/главы** — Preserve: все аудио `-map 0:a?`, субтитры MKV `copy`/MP4 `mov_text`, главы `-map_chapters 0`; Remove: одна аудиодорожка `0:a:0?`, субтитры не маппятся, `-map_chapters -1`.
- **Обложки** — MP4 Preserve (`-map 0:<idx>` + `-c:v:N copy` + `-disposition:v:N attached_pic`), Remove — не маппится; MKV Preserve → typed `Unsupported`.
- **Проверки**: `scripts/test-video-features.sh` (unit 21 + `feature_preservation` 6 passed) и `cargo test -p shrink-video -- --ignored feature_preservation`; фикстуры генерируются host-FFmpeg в тестах: HDR10 10-бит клип, MP4 со вставленным `sv3d` (equirectangular), 5.1 AAC, MKV с 2 AAC + subrip + главой, MP4 с обложкой; HDR10+/DV — синтетическая проверка политики плана.

## Счётчики и UI

- `feature_summary(selection, outputProfile)` возвращает для каждого `FeatureId`: `present_count`, `total_count`, `compat`, `affected_files`, а также срезы по типу/папке/формату.
- В панели плана около каждого переключателя выводится «N из M файлов». При `N=0` переключатель `disabled` (неактивен) с пояснением «В выбранных файлах не найдено».
- При `Incompatible` и `Preserve` — баннер «Формат не поддерживает: <список> — N файлов», запуск заблокирован; доступны: смена формата/контейнера, явное «Убрать» (с предупреждением о потере), исключение затронутых файлов.
- После конвертации post-probe подтверждает каждое `Preserve`; статусы (`сохранено`, `удалено по выбору`, `не поддерживается — не запускалось`) выводятся в результате/истории и участвуют в допуске исходника к удалению.

## Реализация и честные ограничения

- Детекторы живут в Rust (`shrink-image/src/features.rs`, `shrink-video/src/features.rs`), матрица — в `shrink-core/src/{features,compat}.rs`, кэш и probe-обвязка — в `shrink-ffi` и Kotlin. Kotlin-UI переведён на Rust-детекцию (`CoreBridge.probeFeaturesForEntry` → `probe_features`, Room-кэш, `resolve_photo_features`/`resolve_video_features` в плане); локальные Kotlin-правила совместимости удалены (шаги 25.1/29/36).
- Если конкретный тракт сохранения не подтверждён тестом на фикстурах/устройстве (например, HDR10+ или Dolby Vision в выбранной связке), он помечается `Incompatible` или возвращает типизированный `Unsupported`; приложение не делает вид, что сохранило дополнение, а требует осознанного решения пользователя.
- Нативные библиотеки для HEIF/AVIF/Ultra HDR/RAW (`libheif`+`libde265`, `libavif`, `libultrahdr`, `LibRaw`) собраны статически для host и Android (`native/scripts/build-image-libs.sh`) и слинкованы в Rust через `shrink-native` (шаг 12.1; версии/API проверяются `CoreSmokeTest.nativeImageLibsLinked` на эмуляторе). С шага 12.2 (частично): `native_image_probe`/`native_image_decode_to_pam` декодируют AVIF/HEIC/HEIF (libheif, AOM/libde265) и RAW (LibRaw) в промежуточный PAM и определяют Ultra HDR JPEG (`is_uhdr_image`); реальные HEIC/RAW фикстуры — ручной чек-лист. Сохранение gain map/Motion Photo — шаг 13, Rust-probe всех дополнений — шаг 29; HEVC-энкодер (x265 — GPL) не включается, поэтому HEIC-кодирование `Unsupported` (типизированная ошибка `shrink-image`).

### Шаг 13 (частично): сохранение дополнений фото в `convert_photo`

`shrink-image::convert_photo` теперь прогоняет полный цикл: байтовая детекция дополнений источника (`features::detect_photo_features`, для JPEG дополнительно `is_uhdr_image`) → построение `FeaturePlan` через `resolve_photo_features`/`EffectivePolicy` (несовместимое + `Preserve` → `ImageError::FeatureBlocked` → FFI `invalid_settings`) → конвертация по плану → пост-обработка → **post-probe результата** (`verify_feature_plan`, ошибка `ImageError::FeatureVerification` → FFI `verification`).

- **Метаданные JPEG→JPEG** (`metadata_preserve.rs`): FFmpeg теряет EXIF/XMP и не удаляет ICC по `-map_metadata -1`, поэтому движок пересобирает APP-сегменты результата: сохраняет/удаляет ICC (APP2), EXIF/XMP/APP13 по `FeaturePlan`; при `Remove`/`strip_gps` удаляет тег GPSInfo `0x8825` из IFD0 (валидный TIFF-парсер, big/little-endian, смещения данных не сдвигаются — остальные EXIF-теги сохраняются). `strip_metadata` удаляет ICC/EXIF/XMP/GPS; `Remove` только ICC оставляет EXIF/GPS. Для не-JPEG выходов метаданные ведёт FFmpeg (`-map_metadata -1` при удалении), сохранение подтверждает post-probe по PNG/WebP-детекторам; probe метаданных AVIF/HEIC/RAW — шаг 29.
- **Ultra HDR/ProXDR JPEG→JPEG** (`shrink-native::ultrahdr_extract`/`ultrahdr_encode_jpeg` + `convert_ultrahdr`): libultrahdr decoder probe извлекает сжатые base/gainmap JPEG, метаданные gain map и размеры; FFmpeg перекодирует base и gain map по настройкам качества/ресайза (согласованный масштаб gain map); libultrahdr encoder собирает Ultra HDR JPEG заново. Исходный XMP сохраняется по политике метаданных (libultrahdr добавляет ISO 21496-1/MPF и при необходимости ICC); `Remove` gain map + `strip_metadata` даёт обычный JPEG. Post-probe подтверждает `is_uhdr_image` + маркеры. Сохранение gain map в AVIF (libavif) и JXL (16-bit/float HDR) **не реализовано** и с G5.3 помечено `Incompatible` в матрице — при `Preserve` план блокирует конвертацию до выбора JPEG, `Remove` или совместимого формата; защитный `ensure_supported_features` возвращает типизированный `Unsupported` вместо тихой потери.
- **Motion Photo JPEG→JPEG**: `jpeg_main_end`/`motion_trailer` находят полезную нагрузку MP4 после EOI; XMP `GCamera:MicroVideo*` переносится, видео-хвост добавляется к результату (при перекодировании base размер не сдвигает offset от EOF). Выход в несовместимый контейнер (WebP/AVIF/…) блокируется планом; `Remove` Motion Photo + `strip_metadata` (или `Remove` вместе с метаданными) удаляет XMP и не добавляет видео. Парные Live Photo-компаньоны (MOV) и Motion Photo в HEIC не реализованы (HEIC-энкодер отсутствует).
- **Анимации**: детекторы GIF (`gif_frame_count`), APNG (`acTL`/`fcTL`), WebP (`ANMF`/VP8X). Сохранение: GIF→GIF, GIF→WebP (`libwebp` пишет ANMF), APNG→APNG (PNG-выход переключается на `apng`-энкодер при `Preserve`). `Remove` анимации добавляет `-frames:v 1` (для JPEG/BMP/Tiff/PNG/GIF/WebP, включая AVIF `-frames:v 1`). Анимация → AVIF, JXL, HEIC по матрице `Incompatible` (G5.3): при `Preserve` план блокирует загрузку, а защитный `ensure_supported_features` всё равно вернёт типизированный `Unsupported`; несовместимые с анимацией JPEG/BMP/TIFF также блокируются.
- **Альфа**: PNG RGBA→WebP сохраняет альфу (post-probe по `ALPH`/VP8X); PNG→JPEG блокируется при `Preserve` (`Incompatible`), при `Remove` альфа отбрасывается.
- **Проверки**: `scripts/test-image-features.sh` (3 блока: 5 unit-детекторов, `shrink-native` UHDR roundtrip, 5 интеграционных `feature_preservation`) и `cargo test -p shrink-image -- --ignored feature_preservation`; фикстуры генерируются в тестах host-FFmpeg + libultrahdr (Ultra HDR JPEG, Motion Photo JPEG с реальным MP4, анимированные GIF/APNG, PNG с альфой, JPEG с EXIF/GPS/ICC/XMP).


## Android E2E дополнений и сравнение (шаги 40/41/44/49)

- `PhotoFeaturesE2ETest` (эмулятор API 37): реальный `shrink-ffi convert_photo` с Android `libffmpeg.so`/libultrahdr —
  JPEG с EXIF/GPS/ICC сохраняет метаданные и удаляет GPS по политике `gps_location=Remove`;
  Motion Photo JPEG→JPEG сохраняет встроенный MP4 (WebP `Preserve` → typed `invalid_settings`, `Remove`+strip удаляет);
  Ultra HDR JPEG→JPEG проходит libultrahdr roundtrip (AVIF/конфликт `strip_metadata` → typed `unsupported`, `Remove` даёт обычный JPEG);
  HEIC-кодирование → typed `unsupported` без создания файла.
- `FeaturePreservationE2ETest` подтверждает те же metadata/Motion Photo через реальный `ConversionService` и публикацию MediaStore.
- `VideoFeaturesE2ETest`: MKV с 2 AAC + subrip + главами → AV1 MKV с сохранением 2 аудиодорожек, субтитра и глав; синтетический HDR10+ `Preserve` блокируется (`FeatureBlocked`/`invalid_settings`), `Remove` разрешается.
- `CompareMetricsE2ETest`: Rust `compare_metrics` по реальным URI (PSNR/SSIM/MAD, идентичные кадры → PSNR ∞/SSIM 1, разные размеры → честная ошибка) и Media3 `ExoPlayer` реально воспроизводит AV1-выход на эмуляторе (`STATE_READY`, позиция растёт). UI сравнения: `PhotoCompare` (шторка, синхронный зум до 400%, панорама), `VideoCompare` (два синхронных ExoPlayer, seek/слайдер, ±100 мс fallback, ошибка декодера показывается честно), `MetricsPanel` (по кнопке), пробы дополнений оригинала/результата.
- Остаточные границы: анимации/альфа и реальные HDR10/HDR10+/DV/Dolby Vision файлы проверяются host-тестами/ручным чек-листом; реальные HEIC/RAW — env-фикстуры (`docs/device-checklist.md`). `probe_features` для фото классифицирует JPEG/PNG/GIF/WebP/AVIF/HEIC/RAW/JXL (raw codestream `FF 0A` и ISO-контейнер `JXL ` → `format="jxl"`, `decodable=true`); JXL-выход также проверяется декодированием через Android FFmpeg/libjxl в `PhotoConversionE2ETest`.
