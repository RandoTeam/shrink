# Права и доступ к данным

## Принципы

- **Основной путь — доступ ко всей памяти** (`MANAGE_EXTERNAL_STORAGE`): приложение распространяется только через GitHub (APK/App Bundle/исходники), в Google Play не публикуется, поэтому Play-ограничения на это право не применяются. Доступ запрашивается только по явному нажатию на экране доступа с объяснением, что он даёт чтение/запись любых файлов на устройстве.
- **Scoped-режим остаётся полноценным fallback** при отказе: `READ_MEDIA_IMAGES` + `READ_MEDIA_VIDEO` (+ частичный `READ_MEDIA_VISUAL_USER_SELECTED`), Photo Picker, SAF-папка. Без выданного доступа ко всей памяти приложение работает и честно показывает статус «Доступ ко всей памяти не выдан».
- **Минимум и уважение к отказу:** запросы — только по явному действию пользователя, с экраном-обоснованием; отказ/частичный доступ/отзыв — полноценное состояние с альтернативами, а не тупик и не скрытая ошибка.
- `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` не объявляются (устарели и не нужны на API 33+); `ACCESS_LOCAL_NETWORK` не используется (Android 17) и не запрашивается.

## Используемые права и API

| Право/API | Когда | Поведение при отказе |
|---|---|---|
| `MANAGE_EXTERNAL_STORAGE` (`tools:ignore="ScopedStorage"`) | Доступ ко всей памяти: обзор всех папок и чтение/запись файлов (запрос через `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` с URI `package:dev.randoteam.shrink`; fallback — `Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION`; статус — `Environment.isExternalStorageManager()`, перепроверка при возврате в приложение) | остаётся scoped-режим; статус «Доступ ко всей памяти не выдан», кнопки scoped-альтернатив и «Открыть настройки»; при постоянном отказе — инструкция, без повторных всплывающих диалогов |
| `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO` (API 33+) | Полный обзор галереи в scoped-режиме (Android 17, minSdk 34) | остаётся Photo Picker/SAF/частичный доступ |
| `READ_MEDIA_VISUAL_USER_SELECTED` (API 34+) | Пользователь выбрал «Выбрать фото и видео» в системном диалоге | показываем только выбранное; предлагаем расширить/выбрать ещё |
| Photo Picker (`ACTION_PICK_MEDIA`/контракт) | Выбор отдельных файлов без полного доступа | — |
| SAF (`ACTION_OPEN_DOCUMENT_TREE`) + persistable URI | Пользователь выбирает конкретные папки/папку назначения | можно выбрать другой источник/назначение; вывод в MediaStore по умолчанию доступен |
| `POST_NOTIFICATIONS` (API 33+) | Показ прогресса конвертации в шторке | уведомление не показывается; прогресс виден на экране/FGS-статусе; конвертация не ломается; кнопка «Открыть настройки уведомлений» |
| `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` + `PowerManager.isIgnoringBatteryOptimizations()` | Отключение оптимизации батареи для долгой фоновой конвертации (`Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` с URI `package:dev.randoteam.shrink`; fallback — `Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS` с инструкцией) | конвертация работает, но показывается предупреждение, что система может замедлить/остановить её в фоне; статус «Оптимизация батареи включена/неизвестно» |
| `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PROCESSING` (FGS-тип `mediaProcessing`) | Долгая конвертация по явному действию | запуск без FGS не допускается; пользователь видит объяснение; лимит 6 ч на 24 ч в фоне обрабатывается через `Service.onTimeout` с явным уведомлением |
| `MediaStore.createTrashRequest` / `createDeleteRequest` | Удаление исходников по явному выбору | удаление отменяется/частично отклоняется; статус «не удалено» |
| `ACCESS_LOCAL_NETWORK` | не используется (Android 17) | не объявляется |
| `READ_EXTERNAL_STORAGE`, `WRITE_EXTERNAL_STORAGE` | не используются | не объявляются |

## Запросы и обоснование

- Каждый из трёх потоков доступа (вся память / уведомления / оптимизация батареи) показывает карточку со статусом («разрешено» / «не разрешено» / «неизвестно»), объяснением зачем это нужно и кнопкой действия; запрос стартует только по нажатию, без автозапуска диалогов.
- Экран доступа объясняет, что доступ ко всей памяти даёт чтение/запись любых файлов на устройстве и что приложение распространяется через GitHub, а не Google Play; без него приложение работает в scoped-режиме.
- Состояние переживает поворот экрана и смерть процесса; статусы перепроверяются при возврате в приложение (`ON_RESUME`) и после системных экранов настроек.
- Для каждого запроса есть rationale-строки в `res/values/strings.xml` и `res/values-ru/strings.xml` (обоснование и инструкция при отказе).

## Отзыв прав и изменения

- При отзыве прав (в том числе доступа ко всей памяти или разрешения на медиатеку) во время работы: активные обращения к недоступным файлам завершаются типизированной ошибкой; элемент не считается успешным; UI переходит в состояние «доступ ограничен» и предлагает выбрать доступ заново.
- Изменение состава выбранных файлов в Photo Picker обрабатывается как смена `MediaAccessState`; выбор в корзине сбрасывается для исчезнувших id.
- При удалении приложения его собственные staging-файлы удаляются системой; кэш может быть очищен вручную в настройках.

## Проверка

- `bash scripts/check-permissions.sh`: манифест содержит `MANAGE_EXTERNAL_STORAGE` (с `tools:ignore="ScopedStorage"`), `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO`, `READ_MEDIA_VISUAL_USER_SELECTED`, `POST_NOTIFICATIONS`, `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PROCESSING`; в манифесте НЕТ `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE`; rationale-строки для запросов существуют; в документации есть ручной чек-лист системных диалогов (включая «All files access»).
- `AccessRequestsTest` и `PermissionFlowTest` (instrumented, эмулятор API 37): системный экран all-files access и `Environment.isExternalStorageManager()`, работа в scoped-режиме без него, отказ/отзыв, `POST_NOTIFICATIONS`, battery optimization (запрос/отказ/недоступность диалога/возврат из настроек), Photo Picker, SAF.
- G5.5 `SystemDialogsE2ETest` (эмулятор API 37): реальный MediaStore Trash-диалог confirm/cancel для вставленной строки, DocumentsUI выбор SAF-папки с persistable read/write, battery-диалог/возврат; Photo Picker — честный `Assume` на нестабильном system UI; настройки уведомлений проверяются возвратом без потери состояния.
- Ручной чек-лист (`docs/device-checklist.md`): системные диалоги на Android 14–17 на реальном устройстве, включая «All files access», battery optimization, OEM/Photo Picker и удаление.


## Реализация G3 (2026-12-24)

- `permissions/AccessManager.kt`: статусы (`Environment.isExternalStorageManager()`,
  `POST_NOTIFICATIONS`, `PowerManager.isIgnoringBatteryOptimizations`, media permissions),
  Intent-ы `ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` + fallback, battery dialog +
  fallback, app details, notification settings; запуск только по нажатию с обработкой
  `ActivityNotFoundException`/`SecurityException`. `ui/onboarding/{OnboardingScreen,AccessSetupScreen}.kt`
  показывают карточки статусов/обоснования/кнопки, Photo Picker (`PickMultipleVisualMedia`)
  и SAF (`OpenDocumentTree` с persistable read+write). `ui/settings/SettingsScreen.kt` —
  те же доступы + краткие статусы; статусы перечитываются по `resumeTick` (`ON_RESUME`) и
  локальному «Обновить».
- Навигация: `ui/navigation/AppRoute.kt`/`AppNavigator` (`Home/Library/Plan/Progress/Result/
  History/Settings/AccessSetup/Licenses/Compare`), back-stack, `BackHandler`; онбординг
  первого запуска сохраняется в `SettingsStore` (`onboardingDone`).
- Тесты: unit `PermissionFlowTest` (guidance granted/scoped/restricted, grantedMedia,
  Intent actions/data/flags, status consistency, SettingsStore persistence),
  `AppNavigationTest` (back-stack/tab switch). Instrumented `AccessRequestsTest`
  (карточки/системный экран all-files с возвратом без потери UI, scoped-режим/переживание
  recreate, запрос медиа-диалога) и `PermissionFlowTest` (Photo Picker/SAF открывают
  системный UI и возвращаются, уведомления/батарея/refresh). `scripts/check-permissions.sh`
  проверяет манифест, rationale в `values`/`values-ru` (EN default), `locale_config`.
- Ограничение: реальные системные диалоги на Android 14–17/OEM и ручной сценарий отказа
  all-files — в `docs/device-checklist.md` (на эмуляторе API 37 системный экран all-files
  открывается через `AccessRequestsTest`, media-диалог/батарея проверяются аналогично).
