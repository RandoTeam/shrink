# FFI-контракт Rust ↔ Kotlin/CLI

Версия схемы: `FFI_SCHEMA_VERSION = 1` (функция `ffi_schema_version()`).
Мост — **UniFFI 0.33** (`core/crates/shrink-ffi`), Kotlin-биндинги генерируются в пакет
`dev.randoteam.shrink.core` (`app/src/main/java/dev/randoteam/shrink/core/shrink_ffi.kt`),
cdylib `libshrink_ffi.so` собирается под `arm64-v8a` и `x86_64` скриптом
`scripts/build-android-core.sh` (`cargo ndk`).

Все функции, меняющие состояние или выполняющие работу, возвращают типизированный
`Result<String, FfiError>`: `Ok` — JSON-документ результата (`serde`, `snake_case`),
`Err` — `FfiException.Failure(code, detail)` в Kotlin (`code()`/`message()` в Rust).
Поле называется `detail` (а не `message`), потому что в Kotlin `Throwable.message`
уже занято сгенерированным диагностическим геттером. Коды ошибок:
`unsupported | invalid_settings | incompatible_features | permission | not_enough_space |
engine | verification | cancelled | io`. Паника через границу FFI не допускается.
Вызовы с JSON (`*_json`) при битом JSON возвращают `invalid_settings`.

## Типы (Rust, `shrink-core` / `shrink-pipeline` / `shrink-estimate`)

- `MediaKind = photo | video`
- `MediaItem { id, uri, kind, display_name, folder, bucket, capture_date_ms?, date_added_ms?, size_bytes, width?, height?, duration_ms?, mime?, format?, root_folder?, companion_uris?, features[]? }`
- `PhotoSettings { codec, lossless?, quality?, effort?, chroma_444?, resize?, strip_gps?, strip_metadata?, feature_policies? }`
- `VideoSettings { encoder, container, rate, preset?, bit_depth?, film_grain?, film_grain_denoise?, denoise?, sharpen?, deband?, resize?, audio?, feature_policies? }`
- `SelectionQuery { kinds?, date_from_ms?, date_to_ms?, min_size_bytes?, max_size_bytes?, folders?, formats? }`
- `FeatureId` (19 значений, `snake_case`, см. `shrink-core/src/features.rs`), `FeaturePolicy = preserve | remove`,
  `FeatureCompat = lossless | convertible | incompatible`, `FeatureOutcome = not_present | preserved | removed | blocked`
- `OutputProfile = {"kind":"photo","codec":"..."} | {"kind":"video","encoder":"...","container":"...","bit_depth":"...","audio":"..."}`
- `FeaturePlan { output, total_files, entries[], allowed, blocked_file_ids[], blocked_features[], reasons[] }`
- `OutputLayoutConfig { "policy": "mirror_source" | "flat" | "by_media_type" | "custom_rules" }` (`LayoutRequest` — см. `shrink-pipeline/src/layout.rs`)
- `SocInfo { soc_model?, hardware?, board?, manufacturer?, logical_cores?, max_freq_khz?, capacities? }`;
  `SocProfile = generic | snapdragon8_gen3 | snapdragon8_elite` (точные serde-имена!)
- `ThermalPolicy { enabled?, stop_celsius?, resume_override_enabled?, resume_celsius? }`
- `RunPolicy { max_concurrency, charging_only, min_battery_percent, max_fgs_minutes, power_mode?, smart_photo_parallelism? }`
- `PhotoFlowInput` / `PhotoFlowDecision` — см. `shrink-pipeline/src/flow.rs` (все поля `PhotoFlowInput` имеют значения по умолчанию)

## Операции (Rust-функции; Kotlin — camelCase)

| Модуль | Rust / Kotlin | Вход → Выход |
|---|---|---|
| api | `core_version()` / `coreVersion()` | — → строка версии ядра (`0.1.0`) |
| api | `ffi_schema_version()` / `ffiSchemaVersion()` | — → `u32` (= 1) |
| api | `estimate_photo(request_json)` | `{items, settings: PhotoSettings}` → `SelectionEstimate` |
| api | `estimate_video(request_json)` | `{items, settings: VideoSettings}` → `SelectionEstimate` |
| api | `preflight(request_json)` | `{items, target: EstimateTarget, free_bytes, reserve_bytes?}` → `Preflight` |
| api | `native_image_libs_versions()` / `nativeImageLibsVersions()` | — → JSON `{linked: true, libheif, libde265, libavif, libraw, libaom, ultrahdr_encoder_ok}` (реальный вызов C API слинкованных image-libs); если библиотеки не слинкованы — ошибка `unsupported` |
| api | `native_image_probe(request_json)` / `nativeImageProbe` | `{path}` → JSON `{format: jpeg|avif|heic/heif|raw, width?, height?, ultra_hdr, decodable}`: JPEG — `is_uhdr_image` (libultrahdr), AVIF/HEIC/HEIF — libheif (AOM/libde265), RAW — LibRaw; ошибки `unsupported`/`invalid_settings`/`io`/`engine` |
| api | `native_image_decode_to_pam(request_json)` / `nativeImageDecodeToPam` | `{input_path, output_path, max_pixels? (100_000_000)}` → JSON `{format, width, height, bytes_written, rgba, output_path}`: AVIF/HEIC/HEIF (libheif) и RAW (LibRaw) декодируются в PAM P7 (RGB/RGBA 8-бит) для FFmpeg-конвейера; лимит пикселей до аллокации; JPEG/прочие → `unsupported` (Ultra HDR JPEG сохраняется в `convert_photo` JPEG→JPEG через libultrahdr extract/encode, шаг 13) |
| scanner | `ingest_media(batch_json)` | `MediaItem[]` → `{indexed, total}`: upsert по `id`; `indexed` — число уникальных `id` в батче (дубли внутри батча перекрываются последней записью), `total` — всего в индексе |
| scanner | `clear_index()` | — → `{ok, cleared}` |
| scanner | `query_selection(query_json)` | `SelectionQuery` → `{items[], stats{count, photos, videos, total_bytes}}` |
| scanner | `index_stats()` | — → `{count, photos, videos, total_bytes}` |
| features | `feature_summary(request_json)` | `{items, output, policies?}` → `FeaturePlan` («N из M», `allowed`, `blocked_*`) |
| features | `resolve_photo_features(request_json)` | `{items, settings: PhotoSettings}` → `FeaturePlan` (учитывает `strip_metadata`/`strip_gps`) |
| features | `resolve_video_features(request_json)` | `{items, settings: VideoSettings}` → `FeaturePlan` |
| features | `probe_features(request_json)` / `probeFeatures` | `{media_id?, kind: photo\|video, path? \| fd?, format_hint?, ffprobe_path?, ffmpeg_path?}` → `{media_id, kind, features: [FeatureId], probe: {format, width?, height?, ultra_hdr, decodable, alpha?, bit_depth?, has_icc_profile?, auxiliary_images?, top_level_images?}}` для фото (JPEG/PNG/GIF/WebP — байтовый детектор + libultrahdr; AVIF/HEIC/HEIF — libheif: альфа/ICC/EXIF/XMP-блоки/GPS/gain map-маркеры/анимация + `bit_depth`/aux; RAW — LibRaw probe + маркеры метаданных до 8 МиБ) и `{format, width?, height?, duration_ms?, video_codec?, pix_fmt?, video_streams, audio_streams, subtitle_streams, chapters, cover_streams}` для видео (ffprobe + `detect_video_features`); `fd` читается как `/proc/self/fd/<fd>` (не закрывается; для видео используйте `path`, т.к. ffprobe — дочерний процесс); ошибки типизированы `invalid_settings`/`io`/`permission`/`unsupported`/`engine`/`verification` (при ошибке не возвращается ложный пустой список) |
| layout | `plan_layout(request_json)` | `LayoutRequest` → `LayoutPlan { entries[], folders[], mkdir_sequences[] }` |
| soc | `resolve_soc_profile(soc_info_json)` | `SocInfo` → `{info, profile, tuning, thread_plan}` |
| soc | `detect_soc_profile(soc_info_json)` | `SocInfo` → JSON-строка профиля |
| flow | `compute_photo_flow(input_json)` / `photo_flow(input_json)` | `PhotoFlowInput` → `PhotoFlowDecision`; `photo_flow` — алиас для Kotlin-моста (`photoFlow`, шаг 25.1) |
| convert | `convert_photo(request_json)` | `{ffmpeg_path, input_path, output_path, settings, threads?}` → `{output, bytes, codec}`; ошибки: `unsupported` (HEIC-выход, нереализованное сохранение дополнения — gain map/анимация в AVIF/JXL и т.п.), `invalid_settings` (валидация и `FeatureBlocked` — несовместимое дополнение при `Preserve`), `verification` (`ImageError::FeatureVerification`: post-probe не подтвердил сохранение/удаление дополнения), `io`, `engine` |
| convert | `convert_video(request_json)` | `{ffmpeg_path, input_path, output_path, settings, threads?, soc_profile?, input_width?, input_height?}` → `{output, bytes, container, encoder}`; перед запуском ffprobe-план дополнений видео (`FeatureBlocked` → `invalid_settings`, нереализованная политика → `unsupported`), после FFmpeg — post-probe через `ffprobe`/`libffprobe.so` рядом с ffmpeg (кодек `av1`, `pix_fmt`, разрешение, кадры, длительность, аудио/дорожки, субтитры/главы/обложки, цветовые теги, контейнер, feature-plan Preserve/Remove), ошибка `VideoError::Verification` → `verification`; `invalid_settings`/`unsupported`/`io`/`engine` аналогично фото |
| control | `power_threads(mode: u8, logical_cores: u32)` | → `u32` (ступень 1..=5) |
| control | `power_threads_table(logical_cores: u32)` | → `Vec<u32>` (5 значений L1..L5) |
| control | `set_progress_listener(listener: ProgressListener)` | колбэк событий; заменяет прежний |
| control | `clear_progress_listener()` | → `{cleared}` |
| control | `start_job(request_json)` | см. ниже → `{job_id, changed, manifest, flow_decision}` |
| control | `pause_job(job_id)` / `resume_job(job_id)` | → `{job_id, changed, manifest, flow_decision}` |
| control | `pause_all()` / `resume_all()` | → `{changed_job_ids, jobs[]}` |
| control | `cancel_job(job_id)` | → `{job_id, changed, manifest, flow_decision}` |
| control | `set_power_mode(mode: u8)` | → `{power_mode, number, changed_job_ids, jobs[]}` |
| control | `set_thermal_policy(policy_json)` | `ThermalPolicy` → `{thermal_policy, effective_resume_celsius, thermal_paused, changed_job_ids}` |
| control | `thermal_event(temp_tenths: i32)` | десятые °C → `{decision, thermal_temp_c, thermal_paused, effective_resume_celsius, changed_job_ids}` |
| control | `job_manifest(job_id)` | → JSON `JobManifest` |
| control | `job_snapshot(job_id)` | → `{job_id, changed:false, manifest, flow_decision}` |
| control | `list_jobs()` | → массив `{job_id, changed:false, manifest, flow_decision}` |

### `start_job`: управляющий контур и реальный Rust-раннер (шаг 39.1)

Вход: `{job_id?, created_at_ms?, output_root?, items[{media, relative_output_path, input_path?}],
run_policy?, thermal_policy?, photo_flow_input?, ffmpeg_path?, photo_settings?, video_settings?, soc_info?}`.
Путь `relative_output_path` санитизируется (`sanitize_relative_path`); пустой список файлов,
дубликат `job_id`, невалидный `RunPolicy`/`ThermalPolicy`/настройки → `invalid_settings`.
Если в запросе есть `thermal_policy`, она становится действующей глобальной политикой;
при активной температурной паузе новое задание сразу ставится на `thermal_hold`.

**Два режима:**

1. **Без `ffmpeg_path` — управляющий контур (совместимость шагов 25/26).** Создаёт
   манифест (`JobManifest`), переводит в `running`, хранит состояния/флаги, считает
   `PhotoFlowDecision` и рассылает события; медиа не конвертирует (так работают
   существующие контрактные тесты и будущий UI-предпросмотр).
2. **С `ffmpeg_path` — реальный фоновый раннер (шаг 39.1).** Требует `output_root` и
   локальный вход у каждого элемента (`input_path` или `media.uri`, если это
   существующий файл); отсутствие входа → `io`, пустой `output_root` → `invalid_settings`.
   `photo_settings`/`video_settings` по умолчанию `*Settings::default()` и валидируются;
   `soc_info` определяет `SocProfile` (`detect_profile`), `logical_cores` берётся из
   `soc_info`/`photo_flow_input`/доступных ядер.

   Что делает раннер:
   - поток `shrink-runner-<job_id>` диспетчеризует элементы; фото — параллельно в
     пределах `PhotoFlowDecision.workers` (`smart_photo_parallelism`, `queued_photos`,
     `max_concurrency` при отсутствии flow), с `threads_per_worker`; видео — по одному
     после фото, `threads = run_policy.power_mode.threads_for_cores(cores)` (**изменение
     `set_power_mode` действует на следующий файл**), `soc_profile`/размеры входа в
     `VideoRunOptions`;
   - фото конвертирует `shrink_image::convert_photo` (post-probe внутри), видео —
     `shrink_video::spawn_video` + разбор `FfmpegProgress` (`progress pipe:1`) +
     `finish_video` + `verify_video_output` (ffprobe);
   - staging-файл в папке назначения — `.shrink-part-<output_name>` (расширение
     сохраняется для FFmpeg); после успешной верификации — атомарный `rename` в
     выходной путь без перезаписи (существующий файл → ошибка `io`); при ошибке/отмене
     staging удаляется; `.shrink-part*` не остаются;
   - `pause_job`/`pause_all` → `SIGSTOP` всем активным PID (`shrink-exec::pause_pid`),
     `resume_job`/`resume_all` → `SIGCONT` при снятии всех пауз (`thermal_hold` не
     снимается пользовательским resume); `cancel_job` → флаг отмены, `SIGKILL`
     активным PID (`terminate_pid`), очистка staging, все незавершённые элементы
     `cancelled`, финальный `JobState::Cancelled`; `thermal_event` pause/resume так же
     синхронизирует сигналы, не снимая `user_paused`;
   - события несут реальные `item_id`, `state` (`converting`/`paused`/`succeeded`/
     `failed`/`cancelled`), `phase`, `progress` (доля длительности из FFmpeg; фото —
     0 на старте и 1 после завершения, без фиктивного промежуточного прогресса),
     `bytes_written`, `fps`, `overall_percent`, `active_workers` (реально активные
     воркеры), `parallel_workers`, `counts`, `job_state`, `flow_decision`;
   - по завершении всех элементов манифест финализируется через `JobManifest::finalize`
     (`completed`/`partially_completed`/`failed`/`cancelled`) и рассылается финальное
     событие (`overall_percent=100` для `completed`).

   **Честная граница:** активная конвертация **видео** замораживается `SIGSTOP`/`SIGCONT`
   на том же PID; активный фото-воркер (`convert_photo`) не имеет отдельного публичного
   spawn-API, поэтому пауза останавливает диспетчеризацию новых фото и удерживает
   завершение уже конвертируемого фото до resume/отмены (без убийства воркера); отмена
   убивает активные видео-процессы и убирает staging, фото-воркер завершает текущий
   `convert_photo` и очищает staging. Kotlin `ConversionService` пока владеет своим
   FFmpeg-контуром (пауза/прогресс через `Engine.RunningTool`); перевод сервиса на
   `start_job` с реальным раннером и Android E2E 40–41 — следующие шаги G3.

### События прогресса (callback)

`ProgressListener` (`#[uniffi::export(rust, foreign)]`, Kotlin `interface ProgressListener {
fun onEvent(eventJson: String) }`). `JobEvent` (JSON, `snake_case`):
`job_id, item_id?, state? (ItemState, включая paused), phase?, progress (0..1),
overall_percent (0..100), bytes_written, fps?, eta_ms?, message?, feature_statuses[],
flow_decision?, active_workers, parallel_workers, pause_reason? (user|thermal),
thermal_temp_c?, resumed, power_mode?, job_state?, counts?`.

`overall_percent = (завершено_файлов + Σ прогресс_активных) / всего_файлов * 100`;
суммарный прогресс активных ограничен числом незавершённых элементов
(`pending + paused`, пауза не завершает файл); до финализации результат округляется
вниз и ограничен 99, после финализации 100 возвращается только когда все элементы
терминальны (иначе — обычный расчёт, `clamp 0..100`). В управляющем контуре
активных воркеров нет (`active_workers = 0`), `parallel_workers` = `workers` из
`PhotoFlowDecision` (0 при паузе/терминале). `resumed = true` только если задание
реально перешло в `running`; снятие пользовательской паузы при активной температурной
даёт `resumed = false`. Пользовательская пауза и `thermal_hold` независимы
(`JobManifest::resume_user` / `set_thermal_hold`). `flow_decision` пересчитывается
при каждом изменении температуры/мощности/пауз; вход `PhotoFlowInput.thermal_paused`
трактует остановку диспетчеризации (температурная пауза или пользовательская пауза).

## Android-мост

- Kotlin-биндинги используют JNA (`net.java.dev.jna:jna:5.19.1@aar`); `libjnidispatch.so`
  из AAR для `arm64-v8a`/`x86_64` имеет LOAD-выравнивание `0x4000` (проверено `readelf`).
  `abiFilters` — только `arm64-v8a`, `x86_64`; манифест — `extractNativeLibs="true"`,
  упаковка — `useLegacyPackaging = true`.
- Сборка и генерация: `bash scripts/build-android-core.sh` (host-cdylib + `uniffi-bindgen`
  → `app/src/main/java/dev/randoteam/shrink/core/shrink_ffi.kt`, `cargo ndk` → 
  `app/src/main/jniLibs/{arm64-v8a,x86_64}/libshrink_ffi.so`).
- Дымовой тест: `app/src/androidTest/java/dev/randoteam/shrink/CoreSmokeTest.kt`
  (`./gradlew :app:connectedDebugAndroidTest` на эмуляторе API 37), проверяет реальную
  загрузку `.so` и все группы операций, включая события и управление заданиями.
- FFI-вызовы выполняются на фоновых потоках; callback-события приходят из потока,
  меняющего состояние задания (не main thread). При несогласовании версии схемы —
  явная ошибка, а не тихое игнорирование полей.

## Android-мост `CoreBridge.kt` (шаги 25.1/39.1)

Kotlin `ConversionService` больше не запускает FFmpeg и не собирает аргументы: он копирует
входы ContentResolver в cache, вызывает `CoreBridge.startConversionJob` → FFI `start_job`
с `ffmpeg_path`/`output_root`/`items[].input_path`, слушает `ProgressListener`, опрашивает
`jobSnapshot`, пересылает `pause_job`/`resume_job`/`cancel_job`/`thermal_event` и публикует
готовые файлы в MediaStore (`Engine.publish`, `IS_PENDING`→visible). Для Android-бинарников
`shrink-exec::program_command` выставляет `LD_LIBRARY_PATH` на `nativeLibraryDir`
(`libc++_shared.so`), поэтому `libffmpeg.so`/`libffprobe.so` запускаются напрямую.
`CoreSmokeTest.androidRunnerConvertsPhotoAndVideo` на эмуляторе API 37 реально конвертирует
PNG→WebP и MP4→AV1 с ffprobe post-probe через Android-бинарники.

## Ещё не входит в FFI (честные границы)

- Активный фото-воркер (`shrink_image::convert_photo`) не замораживается `SIGSTOP`
  (нужен `spawn_photo` или отдельный процесс-контроль); пауза останавливает
  диспетчеризацию новых фото и удерживает завершение, видео-процессы замораживаются
  на том же PID. Android E2E 40–41 (`PauseResumeE2ETest`, `SmartPhotoFlowE2ETest`,
  полный сценарий сервиса/уведомлений) ещё не написаны — сервис проверен compile +
  smoke-тестом раннера.
- Накопительный кэш дополнений уже есть (Room `id+size+dateModified`, `FeatureCache`,
  `FeatureProbeRepository.probeBatch`), но UI-прогресс/отмена батча и счётчики по
  реальной матрице в выделенных экранах — шаги 36 (G3); реальные HEIC/RAW — ручной env.


## Расширения G2b–G4 (2026-12-24)

- `probe_features` (фото/видео; fd/path; typed ошибки) и `query_selection` с
  `ids`/`text_query` (фильтрация + агрегаты `stats` в Rust); `plan_layout` принимает
  `mirror_source|flat|by_media_type|custom_rules` и `existing_paths` (используется UI
  раскладки/SAF/MediaStore публикацией).
- `compare_metrics(request_json)` → `{ffmpeg_path, input_a, input_b, kind?: "photo"|"video",
  width?, height?, max_dim?}` → `{width,height,psnr_db (null=∞),ssim,mean_abs_diff,identical,compared_pixels}`;
  FFmpeg декодирует первые кадры в PPM P6 (`-frames:v 1 -f image2pipe -vcodec ppm`), Rust
  считает PSNR/SSIM/MAD (окна 8×8 по яркости); разные размеры → `invalid_settings`;
  ошибки FFmpeg/файлов маппятся в общие коды `engine`/`io`/`empty_output`/`verification`.
- `convert_photo`/`convert_video` — однофайловые FFI-обёртки для тестов/интеграции;
  `ConversionService` использует `start_job` c реальным раннером. Kotlin-обёртки:
  `CoreBridge.querySelectionStats`, `layoutPlan(mode,rules,existingPaths)`,
  `compareMetrics`, `compareMetricsForUris`, `resolveSoc` (sysfs info),
  `startConversionJob`/`jobSnapshot`/pause/resume/cancel, `ingestMedia`/`clearMediaIndex`.
- `shrink-ffi` контрактные тесты дополнены `metrics::tests::compare_metrics_rejects_bad_json_and_kind`
  и Rust unit-тестами PSNR/SSIM; Android `CoreSmokeTest` 11/11.
