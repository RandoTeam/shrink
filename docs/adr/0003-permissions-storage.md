# ADR 0003 — Права, хранилище, удаление

Статус: принято (2026-12-23), обновлено решением v3 плана (2026-12-23): доступ ко всей памяти через `MANAGE_EXTERNAL_STORAGE` при GitHub-only дистрибуции.

## Решение

- **Доступ ко всей памяти — основной путь запроса:** `MANAGE_EXTERNAL_STORAGE` (в манифесте с `tools:ignore="ScopedStorage"`), запрос через `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` с URI `package:dev.randoteam.shrink` (fallback `ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION`), статус — `Environment.isExternalStorageManager()`, перепроверка при `ON_RESUME`. Дистрибуция только через GitHub (APK/App Bundle/исходники), публикация в Google Play не планируется, поэтому политика Play на это право не применяется; в UI и документации это объяснено.
- **Scoped-режим — полноценный fallback при отказе:** `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO`, `READ_MEDIA_VISUAL_USER_SELECTED` (частичный доступ API 34+), Photo Picker, SAF-дерево. Без all-files доступа приложение работает в scoped-режиме и честно показывает статус.
- **Прочие права:** `POST_NOTIFICATIONS` для прогресса; `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` с системным диалогом `ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (fallback — страница настроек) и проверкой `isIgnoringBatteryOptimizations()`; foreground service с типом `mediaProcessing` (`FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PROCESSING`). `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` не объявляются; `ACCESS_LOCAL_NETWORK` не используется.
- **Запросы** — только по явному действию пользователя, с экраном-обоснованием и корректным поведением при отказе/отзыве; без автозапуска системных диалогов.
- **Источники:** MediaStore-запросы для фото/видео (с all-files доступом — все папки, без него — scoped-выборка); Photo Picker для выбора отдельных файлов без полного доступа; SAF-дерево (`ACTION_OPEN_DOCUMENT_TREE`) для выбора папок и папки назначения с `takePersistableUriPermission`.
- **Назначение по умолчанию:** `Pictures/Shrink` (фото), `Movies/Shrink` (видео) через MediaStore с `IS_PENDING=1` → запись → проверка → `IS_PENDING=0`. Для SAF — `DocumentFile.createDirectory` по сегментам относительного пути.
- **Раскладка:** `MirrorSource` по умолчанию (подпапки источника повторяются в назначении), `Flat`, `ByMediaType`, `CustomRules`.
- **Удаление исходников:** только по явному выбору пользователя и только для подтверждённых успешных результатов с проверенными дополнениями; «в корзину» — `MediaStore.createTrashRequest`, навсегда — `MediaStore.createDeleteRequest`; SAF — удаление через `DocumentsContract`/`DocumentFile`; учёт связанных компаньонов Live Photo. Частичное/отклонённое системой удаление не считается успешным.
- **Ограничения Android 17:** `ACCESS_LOCAL_NETWORK` не запрашивается; фоновое аудио не воспроизводится без активного UI/FGS; FGS ограничен 6 часами на 24 ч в фоне (обрабатывается отменой/паузой и явным уведомлением через `Service.onTimeout`).

## Ссылки

`developer.android.com/about/versions/17/behavior-changes-17`, `.../behavior-changes-all`, `developer.android.com/develop/background-work/services/fgs/timeout`, `developer.android.com/guide/practices/page-sizes`, `developer.android.com/training/data-storage/manage-all-files`.
