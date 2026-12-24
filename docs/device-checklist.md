# Чек-лист проверки на реальном устройстве (шаг 22+)

Статус в текущем окружении: **реальное Android-устройство отсутствует (эмулятор
API 37 не заменяет Snapdragon 8 Gen 3/Elite, реальную батарею/температуру,
MediaStore-галерею и OEM-поведение FGS). Пункты ниже не отмечены как
проверенные — их нужно пройти вручную на устройстве перед релизом.**

Устройство: `________________` (модель, SoC `SM8750`/`SM8650`, Android 17/API 37,
сборка `________`). Дата: `________`. Прошивка/APK: `________`.

## 1. Установка и права

- [ ] APK устанавливается из GitHub-релиза (не Play), package `dev.randoteam.shrink`,
      minSdk 34 / target 37, `extractNativeLibs=true`.
- [ ] Онбординг/экран доступов: запрос «Доступ ко всей памяти» открывает системный
      экран `ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` с URI
      `package:dev.randoteam.shrink`; при отказе — fallback
      `ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION` и scoped-режим
      (`READ_MEDIA_IMAGES`/`READ_MEDIA_VIDEO`/`READ_MEDIA_VISUAL_USER_SELECTED`/Photo Picker/SAF).
- [ ] Уведомления (`POST_NOTIFICATIONS`) запрашиваются только по нажатию;
      отключение батарейной оптимизации — через системный диалог
      (`ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`/fallback).
- [ ] `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` отсутствуют в манифесте
      (`bash scripts/check-permissions.sh`).

## 2. Сканер, библиотека, выбор

- [ ] Скан MediaStore находит все фото/видео (включая вложенные папки), пагинация/
      обновление при изменении прав; миниатюры Coil.
- [ ] Фильтры (тип/даты/размер/папки/форматы) и сортировки; multi-select;
      «N из M» по дополнениям; disabled-переключатели при N=0.
- [ ] Память: реальные `StatFs`/`StorageStats`, разбивка по типам/папкам, прогноз
      Rust с honest range (`estimate_photo`/`estimate_video`).

## 3. SoC-профиль и мощность (шаги 19/22)

- [ ] `resolve_soc_profile` на устройстве определяет `snapdragon8_gen3` (SM8650/
      pineapple) или `snapdragon8_elite` (SM8750/sun); на эмуляторе — `generic`.
- [ ] `max_photo_workers`: Elite ≤6, Gen3 ≤4; тест `SocProfileTest`/`ResourceInputsTest`.
- [ ] 5 ступеней мощности: переключение во время задания применяется к следующему
      файлу; проверить фактические потоки/время кодирования на 4K-видео.
- [ ] `scripts/benchmark-device.sh` на устройстве: 5 ступеней × пресеты
      «Плёночный архив»/«Баланс»/«Максимум» (время, размер, температура батареи);
      записать результаты в отчёт. Без устройства скрипт печатает `SKIPPED`.
- [ ] `svtav1-params` `lp/pin/tile-*` для Elite/Gen3 реально применяются (ffprobe
      результата, время/размер); `apply_affinity` из оркестратора 39.1 —
      `affinity_applied` на устройстве.

## 4. Температура, пауза, умный поток (шаги 20/21/23)

- [ ] Реальный датчик `BatteryManager.EXTRA_TEMPERATURE`: нагрев/охлаждение →
      `pause` при `stop_celsius`, `resume` при `effective_resume_celsius`
      (автогистерезис и ручной порог), `stay` в гистерезисе.
- [ ] Пользовательская пауза и температурная независимы: thermal не снимает
      Pause, Resume не снимает thermal_hold; уведомление показывает причину.
- [ ] Пауза: активный FFmpeg заморожен (SIGSTOP), staging не растёт, возобновление
      продолжает тот же PID; отмена удаляет `.shrink-part`; убийство процесса
      системой → `Interrupted`, перезапуск файла с нуля.
- [ ] Умный поток фото: `workers ≤ min(CPU,RAM,темп,SoC,очередь)`, активных
      воркеров ≤ workers, `threads_per_worker`; при паузе/0 фото новые не
      запускаются; fake RAM/температура проверяется `SmartPhotoFlowE2ETest`.
- [ ] Уведомление прогресса/FGS `mediaProcessing`: прогресс/проценты/кнопки,
      лимит 6 ч, `onTimeout`; нет FGS-предупреждений в logcat.

## 5. Конвертация и дополнения

- [ ] Фото: JXL/AVIF/WebP/JPEG/PNG, RAW/HEIC-вход, Ultra HDR/ProXDR JPEG→JPEG,
      Motion Photo, анимации GIF/WebP/APNG, альфа, метаданные/GPS; `FeatureBlocked`/
      `Unsupported`/`verification` показываются пользователю.
- [ ] Видео: AV1 SVT-AV1/libaom, фильтры/зерно/10-бит, аудио copy/Opus/AAC,
      несколько дорожек, субтитры/главы/обложка, HDR10/HLG, 360/spatial;
      HDR10+/DV Preserve блокируется, Remove работает; post-probe ffprobe.
- [ ] Публикация: `IS_PENDING`→visible, `MirrorSource` в `Pictures/Shrink`/
      `Movies/Shrink`, без перезаписи, конфликты имён; исходники не удаляются
      без явного подтверждения, компаньоны Live Photo учитываются.
- [ ] Реальные HEIC/RAW фикстуры: `SHRINK_HEIC_FIXTURE=… SHRINK_RAW_FIXTURE=…`
      `cargo test -p shrink-native -- --ignored native_decode_fixture_env`
      + конвертация в приложении; проверить `probe_features` на HEIC/RAW.

## 6. Результаты, история, доступность, релиз

- [ ] Результат: факт vs прогноз, экономия, подпапка каждого файла, статусы
      дополнений; сравнение до/после; история.
- [ ] Доступность: TalkBack-семантика (ступени мощности, температурные пороги,
      smart-flow, SoC, счётчики дополнений, disabled-причины), шрифт до 200%,
      контраст WCAG AA, touch ≥48dp, 360–1920dp, landscape/tablet, уменьшение
      движения.
- [ ] Release-сборка (`bundleRelease`/`lintRelease`, R8, per-ABI), установка и
      сквозной сценарий на устройстве; 16 КБ страницы (`check-16kb.sh`), edge-to-edge,
      predictive back, large-screen.
- [ ] После тестов: приложение остановлено, FGS нет, батарея не разряжается;
      `scripts/check-resources.sh --expect-none` на ПК — чисто.

## Итог

- Проверено на устройстве: `________` (дата, кто).
- Найдено проблем: `________` (ссылки на задачи/логи).
- Не проверено (честно): `________`.
- **Статус G5.8 на 2026-12-24:** физическое устройство Snapdragon 8 Gen 3/Elite отсутствует;
  `bash scripts/benchmark-device.sh` → `SKIPPED`; реальный датчик температуры/нагрев,
  6-часовой FGS `onTimeout`, OEM-диалоги (all-files/SAF/Photo Picker/Trash/battery) и
  реальные HEIC/RAW/HDR10+/DV файлы **не проверены**. Требуется явная подпись пользователя:
  «не проверено на устройстве» (`________`).


## Что уже автоматизировано на эмуляторе API 37 (2026-12-24)

- `CoreSmokeTest` 11/11: UniFFI/JNA, native image libs (libheif/libde265/libavif/LibRaw/libaom/libultrahdr), реальный раннер фото+видео с `libffprobe.so`.
- `ThermalControlTest`, `SocProfileTest`, `ResourceInputsTest`, `SmartPhotoFlowE2ETest`, `PauseResumeE2ETest`, `PhotoPauseQueueE2ETest`, `PowerModeE2ETest`, `SocTuningE2ETest`: thermal/SoC/flow/5 ступеней/пауза (T/тот же PID/staging)/отмена/очередь фото.
- `PhotoConversionE2ETest`, `PhotoFeaturesE2ETest`, `FeaturePreservationE2ETest`, `VideoConversionE2ETest`, `VideoFeaturesE2ETest`, `FullFlowE2ETest`, `MirroredLayoutE2ETest`: реальные конвертации/публикация/история/дополнения.
- `AccessRequestsTest`, `PermissionFlowTest`, `SourceCleanupE2ETest`, `CompareMetricsE2ETest`, `NotificationInstrumentedTest`: доступы/удаление (IntentSender Trash/Delete + прямые файлы/компаньоны), Rust-метрики + Media3 AV1 playback, FGS-уведомления.
- Release APK (R8/minify) установлен на эмулятор и реально сконвертировал фото→JPEG XL и видео→AV1 10-бит; G5.6 `scripts/verify-release-ui.sh` автоматизирует UI-сценарий onboarding→scoped→library→plan→conversion и проверяет `Pictures/Shrink/ShrinkReleaseE2E/release-photo.jxl` + `Movies/Shrink/ShrinkReleaseE2E/release-video.mp4` через MediaStore/`ffprobe`, затем очищает тестовые строки.
- G5.1/G5.2: EN/RU строки в ресурсах (673), `LocalizationTest`/`LocalizationRoborazziTest`, `check-localization.sh`; Roborazzi 37 PNG (вкл. 1920dp/landscape/two-pane); контраст WCAG AA, touch ≥48dp, reduce-motion.
- G5.3/G5.4: калибровка из asset загружается в FFI (`load_calibration`/`calibration_info`), согласованная матрица `Incompatible` и JXL-probe; VP8L alpha bit fix; персистентная Room-очередь (`ServiceQueueE2ETest`, `ServiceTimeoutTest`).
- G5.5/G5.7: batch probe прогресс/отмена/повтор; `SystemDialogsE2ETest` — реальные Trash cancel/confirm, SAF DocumentsUI persistable permission, battery-диалог; Photo Picker — честный `Assume` manual на нестабильном UI; HDR10 10-бит→AV1, GIF→WebP анимация, PNG-альфа→WebP/JPEG.
- Пункты выше, требующие реального Snapdragon, реального 6-часового FGS timeout, OEM-диалогов, HEIC/RAW env-фикстур, реальных HDR10+/DV или ручного восприятия UI, остаются **не отмеченными** — их нужно пройти на устройстве перед релизом.
