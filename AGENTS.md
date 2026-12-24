# AGENTS.md — правила проекта Shrink

Эти правила дополняют глобальный `AGENTS.md` и обязательны для всех агентов и людей в репозитории.

## 1. План и приёмка

- Источник истины — `.opencode/plans/2026-12-23-shrink-android-media-converter.md` (56 пронумерованных шагов + G5-бэклог безопасности/физической приёмки). Шаг считается выполненным только после реальной проверки из его `verify` и обновления чекбокса и todo.
- Каждый функционал проверяется минимум на двух уровнях, критический — на всех: unit (Rust/Kotlin), host-кодек/фикстура, Roborazzi-скриншот, instrumented-тест на эмуляторе API 37, ручной чек-лист для реального устройства.
- Запрещено имитировать функциональность: заглушки интерфейса без реальных данных, фиктивный прогресс, «успешная» конвертация без проверки результата, фейковые счётчики. Нереализованное должно возвращать типизированную ошибку/недоступное состояние с объяснением.

## 2. Rust

- Edition 2024, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; тяжёлые тесты — `#[ignore]` и отдельный прогон.
- Домен, фильтры, прогнозы, feature-матрица и раскладка живут в Rust-крейтах; Kotlin не дублирует бизнес-правила.
- Ошибки библиотек — `thiserror`-enum; `unwrap/expect` запрещены на внешних данных/I/O (в тестах допустимо).
- `unsafe` — только с `// SAFETY:` и тестом; предпочитать безопасные обёртки.
- Скилл `.opencode/skills/rust/` — обязательный справочник; держать его в актуальном состоянии при изменении практик.

## 3. Android и безопасность данных

- minSdk 34, compileSdk/targetSdk 37 (Android 17). Права: доступ ко всей памяти — `MANAGE_EXTERNAL_STORAGE` (запрос через системный экран `Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` с URI `package:dev.randoteam.shrink`, проверка `Environment.isExternalStorageManager()`, fallback `ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION`); scoped-альтернативы и fallback при отказе — `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO`, `READ_MEDIA_VISUAL_USER_SELECTED`, Photo Picker, SAF; `POST_NOTIFICATIONS`; `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (отключение оптимизации батареи); FGS-тип `mediaProcessing` с `FOREGROUND_SERVICE`/`FOREGROUND_SERVICE_MEDIA_PROCESSING`. `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` не объявляются. Приложение распространяется только через GitHub (не Google Play), поэтому ограничения Play на `MANAGE_EXTERNAL_STORAGE` не применяются; без выданного доступа ко всей памяти приложение работает в scoped-режиме.
- Никаких секретов, токенов, ключей подписи в репозитории; release-подпись — из внешних переменных/хранилища.
- Исходники удаляются только после post-probe результата, только при явном решении пользователя, с учётом компаньонов Live Photo; по умолчанию исходники сохраняются.
- Все внешние процессы — без shell, с валидацией аргументов; частичные файлы `.shrink-part` убираются; публикация атомарная (`IS_PENDING` → visible).
- 16 КБ страницы: все `.so`/исполняемые ELF должны иметь LOAD align `0x4000`; проверка `scripts/check-16kb.sh`.

## 4. Дополнения медиа и раскладка

- Дополнения (Live/Motion Photo, Ultra HDR/ProXDR gain map, ICC/EXIF/XMP/GPS, анимации, HDR10/HLG/HDR10+/DV, 360, дорожки, субтитры, главы, обложки) не теряются молча. Матрица `shrink-core` определяет `Lossless/Convertible/Incompatible`; при `Incompatible + Preserve` элемент/выборка блокируется до выбора совместимого формата, явного `Remove` или исключения файлов.
- UI показывает «N из M» файлов с дополнением; при N=0 переключатель `disabled`; при несовместимости — баннер и блокировка запуска.
- Раскладка по умолчанию `MirrorSource`: относительная структура папок выбранного корня повторяется в папке назначения; переопределения — по типу, исходной папке, файлу; без перезаписи, с предпросмотром дерева.

## 5. Лицензии и зависимости

- Только LGPL/BSD/Apache-совместимые сторонние компоненты; FFmpeg без GPL-флагов. Версии и хеши нативных исходников — в `native/versions.lock`; экран лицензий приложения и `docs/licenses.md` обновляются вместе с зависимостями. Исходный код проекта распространяется по лицензии MIT (`LICENSE`, 2026, RandoTeam), что не отменяет обязательств сторонних лицензий.
- Новые зависимости — с обоснованием в ADR/коммите; никаких сетевых вызовов в приложении (вся обработка локальная).

## 6. Наблюдаемость и документация

- README, ROADMAP, CHANGELOG, docs/pipeline.md, docs/verification.md, docs/format-matrix.md, docs/features.md, docs/output-layout.md, docs/permissions.md, docs/design-system.md, docs/notifications.md, docs/android17-compliance.md, docs/resource-hygiene.md — живые документы; `bash scripts/check-docs.sh` (`Docs OK (27 files, 5 ADR)`) и `bash scripts/check-localization.sh` (`Localization OK`) обязательны. Локализация: EN default в `res/values/strings.xml`, RU в `res/values-ru/strings.xml`, все видимые строки через ресурсы/`AppText`; кириллические литералы в Kotlin запрещены; `values-en` не используется. Release UI-приёмка — `SHRINK_RELEASE_* bash scripts/verify-release-ui.sh`.
- В отчётах указывать точные команды и реальный результат; не заявлять успех без вывода.
- Не использовать `git push`, force-reset, перезапись истории, удаление незакоммиченных файлов.
