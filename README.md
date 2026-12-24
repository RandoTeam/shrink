# Shrink — конвертер фото и видео для Android

[English](README.en.md) · **Русский** · [GitHub](https://github.com/RandoTeam/shrink)

![Android 14+](https://img.shields.io/badge/Android-14%2B%20%2F%2017-3DDC84?logo=android&logoColor=white)
![Kotlin](https://img.shields.io/badge/Kotlin-2.5-7F52FF?logo=kotlin&logoColor=white)
![Jetpack Compose](https://img.shields.io/badge/Jetpack%20Compose-Material%203-4285F4?logo=jetpackcompose&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![UniFFI](https://img.shields.io/badge/UniFFI-0.33-000000?logo=rust&logoColor=white)
![Offline](https://img.shields.io/badge/Offline-no%20network-2EA44F)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)

<p align="center">
  <img src="docs/images/00-icon-preview.png" width="160" alt="Иконка Shrink">
</p>

**Shrink** уменьшает коллекцию фото и видео на телефоне и планшете без снижения разрешения и без видимой потери качества. Ядро на Rust находит медиа через MediaStore/SAF, отбирает по типу, датам, размеру, папкам и форматам, показывает реальную память устройства, прогнозирует размер результата, конвертирует фото в **JPEG XL / AVIF / WebP / JPEG / PNG** (HEIC-кодирование в текущей сборке недоступно — возвращает `Unsupported`, пока не подключён совместимый не-GPL HEVC-энкодер) и видео в **AV1 (SVT-AV1 / libaom)** с зерном, резкостью, денойзом, deband и 10-бит, сравнивает «до/после» и сохраняет результаты, повторяя структуру исходных папок. Исходники по умолчанию остаются на месте; удаление — только после проверки результата и явного решения пользователя (в корзину или навсегда, выборочно по типу/папке).

- Пакет: `dev.randoteam.shrink` · minSdk 34 (Android 14) · targetSdk 37 (Android 17)
- UI: Kotlin + Jetpack Compose + Material 3 Expressive (светлая/тёмная тема, Material You, RU/EN)
- Ядро: Rust 2024 (workspace-крейты, UniFFI), FFmpeg-кодеки
- Вся обработка локальная, без сети и телеметрии.

## Возможности

- **Библиотека и поиск:** MediaStore/SAF-сканирование, фильтры по типу, датам, размеру, папкам и форматам, сортировки, сохраняемый выбор и корзина; адаптивная компоновка телефон/планшет (two-pane при ширине ≥840dp).
- **Память и прогноз:** реальная статистика хранилища, калиброванный прогноз размера для фото и видео, режимы мощности, учёт SoC/RAM, температуры и умный поток фото.
- **Фото:** JPEG XL, AVIF, WebP, JPEG, PNG; сохранение метаданных ICC/EXIF/XMP/GPS, альфа-канала, анимаций и Ultra HDR/ProXDR gain map там, где это поддерживает целевой формат. HEIC-выход — типизированный `Unsupported` (не-GPL HEVC-энкодер не подключён).
- **Видео:** AV1 через SVT-AV1/libaom, фильтры (зерно, резкость, денойз, deband), 10-бит, аудио copy/Opus/AAC, дорожки, субтитры, главы, обложка, HDR10/HLG, HDR10+/DV-политика, 360 и spatial-метаданные.
- **Никакой тихой потери:** матрица дополнений `shrink-core` различает `Lossless`/`Convertible`/`Incompatible`; несовместимое дополнение при `Preserve` блокирует запуск до выбора совместимого формата, явного `Remove` или исключения файлов. UI показывает «N из M» файлов с дополнением.
- **Очередь и восстановление:** foreground service с `mediaProcessing`, прогресс/действия в уведомлении, пауза/возобновление, Room-история и персистентная очередь заданий; при `onTimeout` фиксируется `fgs_timeout`, очищаются очередь и staging.
- **Раскладка и публикация:** `MirrorSource` по умолчанию, `Flat`, `ByMediaType`, `CustomRules` с приоритетами и предпросмотром дерева; атомарная публикация через MediaStore `IS_PENDING` и SAF `.shrink-part` → rename.
- **Сравнение «до/после»:** шторка, зум 400% и панорама для фото; синхронизированное воспроизведение Media3, seek и шаг ±100 мс для видео; метрики PSNR/SSIM/MAD из Rust.
- **Безопасное удаление:** только для подтверждённых post-probe успехов и только по явному подтверждению; компаньоны Live Photo учитываются отдельно; частичный отказ не выдаётся за успех.
- **Интерфейс:** Material 3 Expressive, светлая/тёмная/динамическая тема, полная локализация RU/EN, доступность TalkBack, контраст WCAG AA, touch-target ≥48dp и reduced-motion.

## Скриншоты

Ниже — **базовые Roborazzi/Robolectric-эталоны** интерфейса, а не снимки с физического устройства. Они проверяются автоматическими скриншот-тестами и будут обновляться по мере развития UI; происхождение файлов и команда обновления описаны в [docs/images/README.md](docs/images/README.md).

<table>
<tr>
<td align="center"><img src="docs/images/01-onboarding.png" width="240" alt="Онбординг"><br><sub>Онбординг</sub></td>
<td align="center"><img src="docs/images/02-access-setup.png" width="240" alt="Настройка доступов"><br><sub>Настройка доступов</sub></td>
<td align="center"><img src="docs/images/03-home-light.png" width="240" alt="Главный экран, светлая тема"><br><sub>Главный экран</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/04-home-dark.png" width="240" alt="Главный экран, тёмная тема"><br><sub>Тёмная тема</sub></td>
<td align="center"><img src="docs/images/05-home-english.png" width="240" alt="Английская локаль"><br><sub>English UI</sub></td>
<td align="center"><img src="docs/images/06-library-selection.png" width="240" alt="Библиотека с выбранными файлами"><br><sub>Библиотека и выбор</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/07-library-tablet-two-pane.png" width="240" alt="Планшетная two-pane компоновка библиотеки"><br><sub>Two-pane на планшете</sub></td>
<td align="center"><img src="docs/images/08-layout-panel.png" width="240" alt="Панель раскладки результата"><br><sub>Раскладка результата</sub></td>
<td align="center"><img src="docs/images/09-features-blocked.png" width="240" alt="Блокировка несовместимых дополнений при Preserve"><br><sub>Блокировка дополнений</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/10-progress-paused.png" width="240" alt="Прогресс конвертации на паузе"><br><sub>Пауза конвертации</sub></td>
<td align="center"><img src="docs/images/11-result-completed.png" width="240" alt="Завершённый результат"><br><sub>Результат</sub></td>
<td align="center"><img src="docs/images/12-history-partial.png" width="240" alt="История с частичным завершением, тёмная тема"><br><sub>История</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/13-cleanup-dialog.png" width="240" alt="Диалог безопасного удаления исходников"><br><sub>Удаление исходников</sub></td>
<td align="center"><img src="docs/images/14-compare-shutter.png" width="240" alt="Сравнение «до/после»: шторка и зум"><br><sub>Сравнение фото</sub></td>
<td align="center"><img src="docs/images/15-compare-metrics.png" width="240" alt="Метрики качества, тёмная тема"><br><sub>Метрики качества</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/16-soc-panel.png" width="240" alt="Панель SoC и рекомендаций"><br><sub>SoC и рекомендации</sub></td>
<td align="center"><img src="docs/images/17-licenses.png" width="240" alt="Экран лицензий"><br><sub>Лицензии</sub></td>
<td align="center"><img src="docs/images/18-home-tablet.png" width="240" alt="Широкая компоновка главного экрана"><br><sub>Планшетная компоновка</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/19-home-large-font.png" width="240" alt="Увеличенный шрифт 200%"><br><sub>Шрифт 200%</sub></td>
<td></td>
<td></td>
</tr>
</table>

## Форматы и дополнения

| Категория | Поддержка Shrink |
|---|---|
| Фото на выходе | JPEG XL, AVIF, WebP, JPEG, PNG (HEIC-кодирование — `Unsupported`: не-GPL HEVC-энкодер не подключён) |
| Видео на выходе | AV1 (SVT-AV1/libaom), контейнеры MP4/MKV/WebM, аудио copy/Opus/AAC, фильтры и 10-бит |
| Фото-дополнения | Ultra HDR/ProXDR gain map и Motion Photo → JPEG; анимация → GIF/WebP/APNG (alpha поддерживается); ICC/EXIF/XMP/GPS |
| Видео-дополнения | HDR10/HLG, HDR10+/DV-политика, 360/spatial, несколько аудиодорожек, субтитры, главы, обложка |
| Несовместимые сочетания | gain map/анимации в AVIF/JXL, Motion Photo в HEIC и аналогичные пары → `Incompatible`; при `Preserve` запуск блокируется до выбора совместимого формата/`Remove`/исключения файлов |

Подробные матрицы — в [docs/format-matrix.md](docs/format-matrix.md) и [docs/features.md](docs/features.md).

## Архитектура

```
app/            Android-приложение: Kotlin, Jetpack Compose, MediaStore/SAF, Room, Media3, Coil
core/           Rust workspace: shrink-core, shrink-estimate, shrink-pipeline,
                shrink-image, shrink-video, shrink-native, shrink-ffi, shrink-cli, xtask
native/         Закреплённые версии и скрипты сборки кодеков/FFmpeg (host + Android NDK)
design/icon/    Blender-сцена, экспорт и проверка иконки
docs/           Архитектура, ADR, pipeline, verification, format-matrix, features, layout
scripts/        Сборка, проверки, verify-all.sh, release UI E2E, бенчмарки
.opencode/      План проекта и скилл rust
```

Бизнес-правила (домен, фильтры, прогнозы, feature-матрица, раскладка) живут в Rust-крейтах; Kotlin вызывает их через `CoreBridge`/UniFFI и не дублирует. Подробнее — [docs/pipeline.md](docs/pipeline.md), [docs/ffi-contract.md](docs/ffi-contract.md) и 5 ADR в [docs/adr/](docs/adr/).

## Сборка

Предварительно: JDK 21, Rust 1.100+ с Android-таргетами (`aarch64-linux-android`, `x86_64-linux-android`), Android SDK с `platforms;android-37.0`, `build-tools;37.0.0`, `ndk;29.0.14206865`, образ эмулятора `system-images;android-37.0;google_apis;x86_64`.

```bash
# host-кодеки, калибровка и Rust-тесты
bash native/scripts/build-host.sh
bash scripts/verify-rust.sh

# нативные библиотеки и Android-ядро
bash native/scripts/build-android.sh
bash native/scripts/build-image-libs.sh
bash scripts/build-android-core.sh
./gradlew :app:assembleDebug

# полная приёмка на эмуляторе API 37 (release-подпись — из внешних SHRINK_RELEASE_*)
bash scripts/emulator-up.sh
SHRINK_RELEASE_* bash scripts/verify-all.sh
bash scripts/emulator-down.sh
```

Release-сборка использует R8/`shrinkResources`; подпись задаётся только внешними переменными `SHRINK_RELEASE_STORE_FILE`, `SHRINK_RELEASE_STORE_PASSWORD`, `SHRINK_RELEASE_KEY_ALIAS`, `SHRINK_RELEASE_KEY_PASSWORD` и в репозиторий не попадает. Подробности — в [docs/android17-compliance.md](docs/android17-compliance.md) и [docs/resource-hygiene.md](docs/resource-hygiene.md).

## Статус проверки (2026-12-24)

- **Rust:** 193 passed + 36 ignored, `cargo fmt --all --check` и `cargo clippy --workspace --all-targets -- -D warnings` чистые; host-матрицы и калибровка зелёные. VMAF-проверка помечена `SKIPPED`, так как в host FFmpeg отсутствует `libvmaf`.
- **Android unit/Roborazzi:** 102 unit-теста; 37 Roborazzi PNG; `lintDebug`/`lintRelease` — 0 результатов.
- **Android instrumented (AVD API 37):** 59 testcases: 58 passed, 1 skipped (`Photo Picker` — честный ручной `Assume`), 0 failures; проверены реальные MediaStore Trash cancel/confirm, SAF DocumentsUI и battery-диалог.
- **Release:** `check-release.sh` → `RELEASE OK`; `verify-release-ui.sh` → `RELEASE UI OK` — release APK прошёл UI-сценарий и получил JPEG XL (`release-photo.jxl`) и AV1 10-бит (`release-video.mp4`).
- **Полная приёмка:** `SHRINK_RELEASE_* bash scripts/verify-all.sh` → `PASS` (`build/verification-report/status.txt=PASS`); локализация — 673 строки EN/RU без кириллических литералов в Kotlin; документация — 27 живых документов и 5 ADR; `check-resources.sh --expect-none` → `RESOURCES OK`.

Актуальная матрица доказательств и логи — в [docs/verification.md](docs/verification.md).

## Честные ограничения

- Проверка выполнена на эмуляторе API 37, **не на физическом устройстве**. Реальный Snapdragon 8 Gen 3/Elite, датчик температуры и нагрев, 6-часовой FGS `onTimeout`, OEM-диалоги, Photo Picker, `/proc`-бюджет и affinity требуют ручного чек-листа [docs/device-checklist.md](docs/device-checklist.md); `scripts/benchmark-device.sh` без устройства печатает `SKIPPED`.
- Реальные HEIC/RAW-фикстуры через `SHRINK_HEIC_FIXTURE`/`SHRINK_RAW_FIXTURE` и физические HDR10+/DV/HLG-файлы не приложены и не проверены; автоматизированы HDR10 10-бит→AV1, GIF→WebP и PNG-alpha→WebP/JPEG.
- Photo Picker-сценарий в instrumented-тесте отмечен `Assume` (нестабильный системный UI на эмуляторе); загрузка Coil-миниатюр и multitouch-жесты сравнения остаются ручными/частичными пунктами.
- HEIC-кодирование возвращает типизированный `Unsupported`; несовместимые сочетания дополнений при `Preserve` блокируются, а не теряются молча.
- В приложении нет сети, телеметрии и рекламы; вся обработка локальная.

## Документация

- [docs/pipeline.md](docs/pipeline.md) — архитектура конвейера и потоков данных
- [docs/verification.md](docs/verification.md) — уровни и фактические результаты проверок
- [docs/format-matrix.md](docs/format-matrix.md) — форматы и матрица дополнений
- [docs/features.md](docs/features.md) — реализованные возможности и границы
- [docs/output-layout.md](docs/output-layout.md) — раскладка результата
- [docs/permissions.md](docs/permissions.md) — разрешения и scoped-fallback
- [docs/design-system.md](docs/design-system.md) — тема, доступность, адаптивность
- [docs/notifications.md](docs/notifications.md) — FGS, уведомления, очередь и `onTimeout`
- [docs/android17-compliance.md](docs/android17-compliance.md) — Android 17, R8, release-подпись
- [docs/device-checklist.md](docs/device-checklist.md) — ручная проверка на реальном устройстве
- [docs/licenses.md](docs/licenses.md) — сторонние компоненты и обязательства
- [docs/images/README.md](docs/images/README.md) — происхождение базовых скриншотов
- [ROADMAP.md](ROADMAP.md) · [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md)

## Лицензия

Исходный код проекта распространяется по лицензии **MIT** — см. [LICENSE](LICENSE), `Copyright (c) 2026 RandoTeam`. Сторонние компоненты сохраняют собственные лицензии (LGPL/BSD/Apache и другие), перечень и обязательства — в [docs/licenses.md](docs/licenses.md); FFmpeg собирается с `--disable-gpl --disable-nonfree`, без GPL-флагов.
