# Roadmap

Статусы: `[ ]` запланировано, `[~]` реализовано/проверено частично (границы описаны в docs), `[x]` принято в релизной приёмке.

## v0.1 — Фундамент (этапы 0–1)

- [x] Исследование, 5 ADR, скилл Rust, git-каркас, документация (`check-docs.sh` 27 файлов + 5 ADR)
- [x] Cargo workspace: домен, фильтры (вкл. `ids`/`text_query`), feature-модель/матрица совместимости
- [x] Прогноз размера (калибровка шага 18) и preflight памяти
- [x] Конвейер заданий, раскладка `MirrorSource`/`Flat`/`ByMediaType`/`CustomRules`, публикация, политика удаления

## v0.2 — Кодеки и качество (этап 2)

- [x] Нативные зависимости host/Android (FFmpeg без GPL, SVT-AV1, libaom, libjxl, libwebp, libopus, libultrahdr, LibRaw, libheif/libde265); `native/versions.lock`
- [~] Фото-конвейер: JXL, AVIF, WebP, JPEG, PNG, GIF, BMP, TIFF; RAW/HEIC/HEIF/AVIF native decode/probe; HEIC-кодирование `Unsupported`; остатки 12.2-R (реальные HEIC/RAW фикстуры — ручной env) и 13-R1/R2 (gain map AVIF/JXL, анимации AVIF/JXL, HEIC Motion/компаньоны)
- [~] Сохранение дополнений фото: Motion Photo JPEG→JPEG, Ultra HDR/ProXDR JPEG→JPEG (libultrahdr), ICC/EXIF/XMP/GPS (удаление GPSInfo), анимации GIF/WebP/APNG, альфа + post-probe; Android E2E подтвердил metadata/Motion/Ultra HDR и typed FeatureBlocked/Unsupported/HEIC; остальное — 13-R
- [x] Кросс-сборка Android (arm64-v8a/x86_64) и 16 КБ страницы (`16KB OK: ELF 26`)
- [x] Реальный Rust-раннер `start_job` (фото/видео, SIGSTOP/SIGCONT/cancel, staging `.shrink-part`, события/flow) и переключение Kotlin `ConversionService`/`Engine` на него
- [x] Kotlin→Rust FFI (`CoreBridge.kt`, `probe_features`, `query_selection`, `plan_layout`, `compare_metrics`; дубли бизнес-правил удалены, `rg` пуст)
- [x] Мощность/пауза/температура/SoC/умный поток + Android E2E (`ThermalControlTest`, `SocProfileTest`, `ResourceInputsTest`, `PauseResumeE2ETest`, `PhotoPauseQueueE2ETest`, `SmartPhotoFlowE2ETest`, `PowerModeE2ETest`, `SocTuningE2ETest`); реальный Snapdragon/6ч FGS — ручной чек-лист (`device-checklist.md`)
- [x] Видео-конвейер AV1: SVT-AV1/libaom, фильтры/зерно/10-бит, MP4/MKV/WebM, аудио copy/Opus/AAC/многодорожечность, субтитры/главы/обложки/360/HDR10/HLG, post-probe; host-матрицы + Android E2E (`VideoConversion` 10-бит+аудио, `VideoFeatures` MKV 2 аудио/субтитры/главы/HDR10+ блокировка)
- [x] Пресеты качества и отчёт (`quality-bench.sh`: фото 28/28, видео 25/25; VMAF SKIPPED без libvmaf)

## v0.3 — Приложение (этапы 3–4)

- [x] Gradle/Compose/UniFFI/тема/навигация/онбординг/права/Roborazzi (шаги 24, 26–27, 32; 31 эталон 360/768/1280 light/dark, fontScale 200%)
- [x] Сканер MediaStore, фильтры/сортировки/даты/агрегаты через Rust `query_selection`, пагинация, Coil-миниатюры, multi-select и сохраняемая корзина
- [x] Экран памяти и аналитика (реальные `StatFs`, разбивка по типам/папкам/форматам, Rust-прогноз)
- [~] Обнаружение дополнений, кэш Room (`id+size+dateModified`, typed ошибки, `probeBatch` с прогрессом/отменой), счётчики «N из M», панель с блокировками/диалогом «Убрать»/исключением файлов; реальные HEIC/RAW — ручной env
- [x] Назначение вывода: MediaStore `IS_PENDING`→visible, SAF persistable-дерево с `.shrink-part`→rename и очисткой, проверка места/валидности до старта, выбор папки; реальный системный SAF-пикер/диалог — ручной чек-лист
- [x] План конвертации: пресеты, target-bitrate, расширенные настройки, прогноз с диапазоном/свободным местом, панель дополнений, раскладка с деревом/правилами и приоритетом
- [x] FGS `mediaProcessing`, тихое уведомление с прогрессом/действиями/итогом, очередь, WakeLock, `chargingOnly`, `onTimeout` 6 ч, Room-история/восстановление `interrupted`/очистка staging, прогресс ≤100, `NotificationInstrumentedTest`; реальный 6ч timeout — ручной чек-лист
- [x] Фото/видео E2E API 37 (59 instrumented testcases: 58 passed + 1 Photo Picker Assume), результат, история, безопасное удаление (MediaStore Trash/Delete IntentSender, SAF/файлы, Live Photo компаньоны с согласием, частичный отказ без ложного успеха), сравнение «до/после» (шторка/зум 400%/панорама, Media3 синхронное AV1-воспроизведение + покадровый fallback, Rust PSNR/SSIM/MAD)

## v1.0 — Полировка и релиз (этап 5)

- [x] Настройки, лицензии, тема system/light/dark/dynamic, раскладка/политика по умолчанию, все доступы/SoC/температура; полная EN/RU-локализация (673 строки, `AppText`, `values-ru`, `check-localization.sh`)
- [x] Иконка из Blender (`design/icon/*`, `ICON OK`: adaptive foreground/background/monochrome, mipmaps, legacy/round, Play 512, preview)
- [x] Доступность/адаптивность: семантика TalkBack, reduce-motion, two-pane Library ≥840dp, max-width 960/1440dp, контраст WCAG AA, touch ≥48dp, переходы/sharedBounds, Roborazzi 37 PNG (360/768/1280/1920, landscape, two-pane, fontScale 200%); instrumented Coil-жесты — ручной остаток
- [x] Аудит Android 17 и release: edge-to-edge, predictive back, FGS mediaProcessing, scoped+all-files, 16 КБ, R8/minify + proguard JNA/UniFFI/Room, внешняя подпись, `check-release.sh`; release APK реально установлен и конвертировал фото/видео на эмуляторе
- [x] Сквозная приёмка `verify-all.sh` (Rust 193 passed+36 ignored, host-матрицы, Gradle 102 unit / 37 Roborazzi / 59 connected testcases, release check + release UI E2E, icon, docs, `PASS`), гигиена ресурсов `check-resources.sh --expect-none` → `RESOURCES OK`
- [x] G5.1–G5.6: EN/RU локализация (673 строки, `check-localization.sh`, DataStore удалён), доступность/адаптив/движение (контраст, touch 48dp, two-pane, 1920/landscape, Roborazzi 37 PNG), калибровка в FFI + честная матрица + JXL/VP8L-probe, персистентная очередь/onTimeout-тесты, batch probe progress/cancel, системные Trash/SAF/battery диалоги, release UI E2E (`RELEASE UI OK`) и lint 0
- [~] G5.7: Android E2E HDR10 10-бит→AV1, GIF/PNG-альфа анимации/альфа закрыты; реальные HEIC/RAW (`SHRINK_HEIC_FIXTURE`/`SHRINK_RAW_FIXTURE`) и реальные HDR10+/DV/HLG на устройстве остаются ручными
- [ ] G5.8: ручной чек-лист на физическом Snapdragon 8 Gen 3/Elite (`docs/device-checklist.md`), реальный 6ч FGS timeout, OEM-диалоги, HEIC/RAW/HDR файлы; `benchmark-device.sh` без устройства → `SKIPPED`
- [ ] G5.9: финальная синхронизация/очистка pre-existing артефактов в корне и решение о коммитах/push — только по явному согласию пользователя

## После v1.0 (идеи)

- Пакетная очередь с расписанием «только на зарядке/ночью» (условие зарядки уже есть)
- Экспорт отчётов экономии по папкам
- Расширенные shared-element переходы и instrumented Coil/multitouch-жесты (базовые переходы/two-pane/EN-RU уже закрыты в G5.1–G5.2)
- Дополнительные энкодеры при подтверждённой поддержке (например, HDR10+ на устройстве)
- Плагин/CLI для десктопа на том же Rust-ядре (`shrink-cli`)
