# Аудит Android 17 (API 37) и release-сборки (шаг 48)

## Манифест и платформа

- `package dev.randoteam.shrink`, `minSdk 34` (Android 14), `targetSdk 37` (Android 17),
  `compileSdk 37` (`compileSdkMinor = 2`), `versionName 0.1.0`.
- Edge-to-edge: `MainActivity.enableEdgeToEdge()`, Compose `Scaffold` учитывает `padding`.
- Predictive back: `android:enableOnBackInvokedCallback="true"` в `<application>`;
  Compose `BackHandler` отдаёт системный back на вложенных маршрутах, на корневых вкладках
  работает системный выход.
- Нет сети: `android:usesCleartextTraffic="false"`, приложение не содержит сетевых вызовов,
  `ACCESS_LOCAL_NETWORK` не запрашивается и не объявляется; рекламных/аналитических SDK нет.
- Резервное копирование отключено: `android:allowBackup="false"`; `localeConfig` ссылается
  на `res/xml/locales_config.xml` (`ru`, `en`); тема запуска — системная NoActionBar,
  Compose-тема `ShrinkTheme` с system/light/dark и Material You.
- Иконка: `android:icon="@mipmap/ic_launcher"`, `roundIcon="@mipmap/ic_launcher_round"`,
  adaptive (`mipmap-anydpi-v26/ic_launcher*.xml`): background/foreground/monochrome;
  legacy PNG и round для mdpi…xxxhdpi; Play 512 и preview в `design/icon/`;
  Blender-сцена `design/icon/shrink_icon.blend`.
- Большие экраны/поворот: `android:resizeableActivity="true"`, `configChanges` включает
  `orientation|screenSize|keyboardHidden|uiMode` (состояние Compose переживает поворот,
  доступы перечитываются в `onResume`). Roborazzi-эталоны 360/768/1280 dp light/dark и
  fontScale 200% (`ResponsiveRoborazziTest`).

## Службы, уведомления, батарея

- `ConversionService`: `foregroundServiceType="mediaProcessing"`, разрешения
  `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PROCESSING`, `POST_NOTIFICATIONS`
  (runtime, только по нажатию), `WAKE_LOCK`, `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`.
  `startForeground` вызывается сразу при старте задания; `onTimeout(startId, fgsType)`
  обрабатывает лимит 6 ч; `WakeLock` partial с таймаутом 6 ч освобождается в `finally`;
  настройка «только при зарядке» проверяет sticky-статус батареи до старта.
- Канал уведомлений тихий (`IMPORTANCE_LOW`, без звука/вибрации), прогресс через
  `setProgress`, throttle 500 мс, действия Пауза/Продолжить/Отмена, итоговое уведомление
  не ongoing и auto-cancel; подробности — `docs/notifications.md`.
- Пользовательская и температурная паузы независимы; `SIGSTOP`/`SIGCONT`/`SIGKILL`
  применяются только к собственным дочерним FFmpeg-процессам; `SIGSTOP` проверен
  `PauseResumeE2ETest` (состояние `T` в `/proc`, staging не растёт, тот же PID после resume;
  отмена очищает staging). Фото-воркер `convert_photo` не является отдельным процессом:
  пауза останавливает диспетчеризацию и удерживает завершение/публикацию, активный файл
  завершает текущую конвертацию (зафиксировано `PhotoPauseQueueE2ETest` и UI-текстом).

## Хранилище и права

- `MANAGE_EXTERNAL_STORAGE` объявлен с `tools:ignore="ScopedStorage"` и запрашивается
  только по нажатию через `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION`
  (`package:dev.randoteam.shrink`) с fallback `ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION`;
  проверка `Environment.isExternalStorageManager()`, перечитывание статусов в `onResume`.
  Приложение распространяется через GitHub (APK/AAB/исходники), не Google Play, что
  обосновывает all-files access; без него работает scoped-режим: `READ_MEDIA_IMAGES`,
  `READ_MEDIA_VIDEO`, `READ_MEDIA_VISUAL_USER_SELECTED`, Photo Picker, SAF.
  `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` не объявляются (проверка
  `scripts/check-permissions.sh`).
- Публикация результатов: MediaStore `IS_PENDING=1` → запись → `IS_PENDING=0`
  (`MediaStoreSink`), при ошибке черновик удаляется; SAF-дерево — persistable permission,
  вложенные папки через `DocumentsContract`, запись в `.shrink-part-<имя>` и `renameDocument`,
  частичный документ удаляется при ошибке (`SafSink`). Предпросмотр раскладки и
  свободного места выполняются до старта. Удаление исходников — только подтверждённых
  успешных с проверенным post-probe результатом, по явному выбору и подтверждению:
  MediaStore `createTrashRequest`/`createDeleteRequest` (IntentSender), SAF/файлы напрямую;
  отмена/отказ/частичное удаление не выдаются за успех (`docs/permissions.md`,
  `SourceCleanupE2ETest`).

## 16 КБ, R8 и подпись

- Все ELF (.so/исполняемые) в `native/prebuilt/android` и `app/src/main/jniLibs` имеют
  LOAD-сегменты `0x4000` (`scripts/check-16kb.sh`). В APK/AAB упакованы `arm64-v8a` и
  `x86_64`: `libshrink_ffi.so`, `libffmpeg.so`, `libffprobe.so`, `libc++_shared.so`,
  `libjnidispatch.so` (+ androidx.graphics.path); все 14 ELF в APK/AAB проходят 16 КБ
  проверку, APK выровнен `zipalign -c -P 16 4`; AAB содержит оба ABI и использует
  per-ABI split (`bundle { abi { enableSplit = true } }`).
- Release: `isMinifyEnabled = true`, `isShrinkResources = true`,
  `app/proguard-rules.pro` сохраняет UniFFI/JNA (`com.sun.jna.**`, поля `peer`,
  `dev.randoteam.shrink.core.**`), Room/KSP-сущности/DAO и metadata; тестовые
  Robolectric/Roborazzi в APK не входят. Проверено реальным запуском release APK на
  эмуляторе API 37: онбординг → scoped-режим → библиотека (Rust `query_selection`
  через JNA) → план → конвертация 2 фото (PNG/JPEG→JPEG XL) + видео (MP4→AV1 10-бит)
  → публикация в `Pictures/Shrink/ReleaseTest` и `Movies/Shrink/ReleaseTest`; `ffprobe`
  подтвердил `jpegxl` 64×48 и `av1` 32×24 `yuv420p10le`. G5.6: `scripts/verify-release-ui.sh`
  автоматизирует этот сценарий через UiAutomator на собственном AVD (установка внешне
  подписанного APK, seeding MediaStore, onboarding→scoped→library→plan→conversion,
  проверка `Pictures/Shrink/ShrinkReleaseE2E/release-photo.jxl` и
  `Movies/Shrink/ShrinkReleaseE2E/release-video.mp4` через MediaStore/ffprobe, очистка);
  интегрирован в `verify-all.sh`. `lintDebug`/`lintRelease` — 0 предупреждений/ошибок
  (`app/lint.xml` фиксирует обоснованные ignore для JNA/KTX/Typos/BatteryLife).
- Подпись release не хранится в репозитории: Gradle читает `SHRINK_RELEASE_STORE_FILE`,
  `SHRINK_RELEASE_STORE_PASSWORD`, `SHRINK_RELEASE_KEY_ALIAS`, `SHRINK_RELEASE_KEY_PASSWORD`
  из внешнего окружения/хранилища. Без них release-артефакт собирается, но не подписывается
  (и `check-release.sh` это честно отклоняет). Для локальной приёмки использовался
  временный keystore в `/tmp/opencode` (в репозиторий не добавлялся).

## Проверка

```bash
./gradlew :app:lintDebug :app:assembleDebug :app:testDebugUnitTest :app:verifyRoborazziDebug
SHRINK_RELEASE_STORE_FILE=... SHRINK_RELEASE_STORE_PASSWORD=... \
SHRINK_RELEASE_KEY_ALIAS=... SHRINK_RELEASE_KEY_PASSWORD=... \
  ./gradlew :app:lintRelease :app:assembleRelease :app:bundleRelease
bash scripts/check-release.sh     # RELEASE OK; build/release-check.txt
bash scripts/check-localization.sh # Localization OK (673 strings, EN default + RU, 0 Cyrillic literals)
SHRINK_RELEASE_* bash scripts/verify-release-ui.sh # RELEASE UI OK
bash scripts/check-16kb.sh        # 16KB OK: ELF 26
bash scripts/check-permissions.sh # Permissions OK
```

`scripts/check-release.sh` проверяет AAB/APK: package/minSdk 34/targetSdk 37, оба ABI,
разрешённый/запрещённый набор permissions, `usesCleartextTraffic=false`,
`enableOnBackInvokedCallback=true`, `foregroundServiceType=mediaProcessing`, `localeConfig`,
`allowBackup=false`, подпись (`jarsigner`/`apksigner`), 16 КБ alignment ELF, `zipalign`,
иконку (`design/icon/verify.py`) и наличие обязательных документов. Отчёт —
`build/release-check.txt`.

## Честные границы

- Реальный 6-часовой `onTimeout`, OEM-поведение системных диалогов и ручной чек-лист
  `docs/device-checklist.md` не проверены на физическом устройстве (в окружении только
  эмулятор API 37). На эмуляторе G5.5 `SystemDialogsE2ETest` автоматизирует отмену и
  подтверждение MediaStore Trash-диалога для реальной строки и выбор SAF-папки через
  DocumentsUI с persistable permission; Photo Picker на нестабильном system UI — честный
  `Assume`/ручной статус.
- Sysfs-частоты/capacity на реальном Snapdragon и профили Gen 3/Elite проверены
  синтетически/host-кодированием; на эмуляторе профиль `generic`.
- G5.1: локализация закрыта — EN default + `values-ru` (673 строки), `AppText`, `localeConfig ru/en`,
  `check-localization.sh`, `LocalizationTest`; `values-en` удалён. Непереведённых русских
  литералов в Kotlin нет. Остаётся только ручная проверка переключения системной локали
  на физическом устройстве (G5.8).
