# Shrink — публикация публичного GitHub-репозитория RandoTeam/shrink и оформление README (v2)

> **Ревизия v2 (2026-12-24): анализ и адаптация плана публикации v1 по фактическому состоянию репозитория. Статус — awaiting approval.**
> По решениям пользователя: один **публичный** репозиторий `RandoTeam/shrink`; корневая лицензия **MIT**; README **RU + EN**; в коммит идут только исходники, документация, тесты, Roborazzi-эталоны и необходимые ассеты — без сгенерированных бинарников, native-исходников/prebuilt, тестовых артефактов в корне и секретов. Push в `main` выполняется только после явного одобрения этого плана; план v11 (`2026-12-23-shrink-android-media-converter.md`) остаётся в статусе `awaiting approval` до отдельного решения пользователя.

## Goal

Создать в GitHub-аккаунте `RandoTeam` публичный репозиторий `RandoTeam/shrink` и опубликовать в нём чистый исходный срез **Shrink**: `app/`, `core/`, `native/scripts` + `native/versions.lock`, `scripts/`, `docs/` (27 документов + 5 ADR), `design/icon/`, `.opencode/`, Roborazzi-эталоны, тестовые фикстуры, корневую лицензию **MIT**, двуязычное описание `README.md` (RU) + `README.en.md` (EN) и 20 базовых изображений в `docs/images/` с пояснением их происхождения. Сделать один initial-коммит в `main`, запушить его в новый публичный репозиторий с описанием и topics, проверить удалённое дерево на отсутствие запрещённых файлов и секретов и предоставить отчёт с URL, SHA и составом публикации.

## Анализ плана v1 → адаптация v2

### Фактическое состояние репозитория (проверено 2026-12-24)

- Локальный git-репозиторий инициализирован, **коммитов нет**, `origin` отсутствует; в индексе уже лежат 21 файл раннего каркаса (документы, ADR, скилл Rust), остальные файлы — untracked. Ветка до первого коммита должна быть явно приведена к `main`.
- Локальная git-identity сейчас placeholder: `Shrink Dev <dev@shrink.local>` — для публичного коммита её нужно заменить (план предлагает `RandoTeam <RandoTeam@users.noreply.github.com>`; если нужен другой автор — сообщить до выполнения).
- GitHub CLI установлен, вход выполнен под аккаунтом `RandoTeam` (scopes: `gist`, `read:org`, `repo`, `workflow`). Репозиторий `RandoTeam/shrink` ранее не существовал; перед созданием это проверяется повторно.
- `.gitignore` уже исключает `build/`, `core/target/`, `target/`, `native/{src,prebuilt,host,build,.downloads}/`, `.gradle/`, `.runtime/`, `local.properties`, `*.jks`, `*.keystore`, `.env*`; Roborazzi-эталоны явно разигнорированы (`!app/src/test/screenshots/`, `!app/src/test/screenshots/*.png`). **Не исключены:** `.kotlin/`, `app/src/main/jniLibs/` (203 МБ `.so`) и pre-existing тестовые медиа в корне (`attach.mkv`, `cover*`, `hdr10*`, `spher_test.mp4`).
- В `app/src/test/screenshots/` лежат **37 PNG** Roborazzi-эталонов: onboarding, access setup, home light/dark/1280/1920/landscape/large-font, EN-локаль, library phone/two-pane, layout/feature panels, progress/result/history/cleanup, compare, thermal/SoC, licenses, empty/error.
- `README.md` есть только на русском (актуальные числа и ограничения в целом верны, но строка «commits/push не выполнялись» устареет после публикации); `README.en.md`, `LICENSE`, `docs/images/` отсутствуют. `docs/licenses.md` содержит только перечень сторонних компонентов — корневая MIT-лицензия не описана. В `design/icon/` есть `preview.png` (hero) и `play_512.png`.
- `scripts/check-docs.sh` требует `status: approved` в плане v11; пока v11 остаётся `awaiting approval`, он ожидаемо печатает `PLAN not approved`. Статус v11 в рамках этой публикации не подменяется.

### Пробелы v1, устранённые в v2

1. **Не было точной проверки ссылок:** вместо placeholder `<проверка markdown-ссылок>` добавляется воспроизводимый `scripts/check-readme-links.py` (только stdlib Python) и проверка им README RU/EN, `docs/licenses.md`, `docs/images/README.md`.
2. **Не был зафиксирован набор скриншотов:** в v2 задано точное соответствие 20 файлов (19 экранов приложения + иконка) из конкретных Roborazzi-эталонов в `docs/images/` с понятными именами и `docs/images/README.md` с происхождением и командой обновления эталонов.
3. **Placeholder git-автор:** добавлен шаг проверки аккаунта GitHub и установки локального автора `RandoTeam <RandoTeam@users.noreply.github.com>`, ветки `main` и проверки отсутствия remote до коммита.
4. **Лицензии не синхронизированы:** добавлены шаги создания `LICENSE` (MIT, 2026, RandoTeam), раздела о лицензии исходного кода в `docs/licenses.md` (со ссылкой `../LICENSE`, отдельно от LGPL/BSD/Apache-компонентов) и упоминания MIT в `AGENTS.md` §5 и обоих README.
5. **README не отражал публикацию:** v2 требует убрать из README фразу «commits/push не выполнялись», заменить статус на актуальный (реализовано по плану v10 + G5; фактические числа проверок), добавить ссылку на GitHub-репозиторий, бейджи, сетку скриншотов, архитектуру, сборку, честные ограничения и индекс документации; English-версия повторяет структуру.
6. **Не был описан контроль коммита:** добавлены проверки `git diff --cached --check`, запрещённых путей/расширений, обязательных файлов, секретов, файлов >50 МиБ, а также аудит удалённого дерева `git ls-tree` после push.
7. **Не зафиксированы границы публикации:** явно указано, что не создаются tags/releases/GitHub Actions/Pages; не делаются force-push/rewrite; ветка — `main`; репозиторий — `PUBLIC`; описание и 11 topics заданы точно; отчёт содержит URL, SHA, число файлов, размер и исключения.
8. **Скриншоты — базовые, не с физического устройства:** README и `docs/images/README.md` будут явно называть их Roborazzi-эталонами (Robolectric), а ручные проверки на реальном Snapdragon остаются в `docs/device-checklist.md`.

## Done when

- [x] `.gitignore` дополнен `.kotlin/`, `app/src/main/jniLibs/` и pre-existing медиа в корне; `git check-ignore` подтверждает исключения, а `git ls-files --others --exclude-standard` не показывает запрещённые пути.
- [x] В корне есть `LICENSE` (стандартный текст MIT, `Copyright (c) 2026 RandoTeam`); `docs/licenses.md` содержит раздел о MIT-лицензии исходного кода и ссылку `../LICENSE`, отдельно перечисляя LGPL/BSD/Apache-компоненты; `AGENTS.md` §5 отражает MIT; README RU/EN содержат раздел «Лицензия».
- [x] В `docs/images/` лежат ровно 20 PNG с заданными именами (валидные PNG, ненулевой размер, суммарно ≤10 МиБ) и `docs/images/README.md` с таблицей происхождения; все изображения используются в README.
- [x] `python3 scripts/check-readme-links.py README.md README.en.md docs/licenses.md docs/images/README.md` → `README LINKS OK`; `README.md` и `README.en.md` взаимно ссылаются друг на друга, не содержат `TODO/TBD/FIXME`, содержат MIT и актуальные факты без фразы «commits/push не выполнялись».
- [x] Автор коммитов — `RandoTeam <RandoTeam@users.noreply.github.com>`, ветка `main`, remote до создания репозитория отсутствует; создан root initial-коммит `Initial release: Shrink 0.1.0` (служебные коммиты с обновлением чекбоксов плана допускаются), `git status --porcelain` пуст.
- [x] В индексе и удалённом дереве нет `jniLibs`, `native/{src,prebuilt,host,build}`, `build/`, `core/target`, `local.properties`, `.runtime`, `.gradle`, `.kotlin`, `.so`/`.a`/`.o`/`.apk`/`.aab`, keystore/`.jks`, `attach.mkv`, `cover*`, `hdr10*`, `spher_test.mp4`; нет секретов из сильных шаблонов; нет файлов >50 МиБ.
- [x] Создан публичный `RandoTeam/shrink` с описанием и 11 topics; `gh repo view` показывает `PUBLIC` и `main`; `git ls-remote origin refs/heads/main` равен локальному `HEAD`; в удалённом дереве присутствуют README RU/EN, LICENSE, 20 PNG в `docs/images/`, `scripts/check-readme-links.py`.
- [x] `bash scripts/check-localization.sh` → `Localization OK`. `bash scripts/check-docs.sh`: если пользователь отдельно одобрит v11 — `Docs OK (27 files, 5 ADR)`; до этого — честно зафиксированный ожидаемый `PLAN not approved` без изменения статуса v11.
- [x] Финальный отчёт: URL репозитория, SHA коммита, число файлов, размер репозитория, список 20 изображений, что исключено, результат проверок секретов/ссылок/локальных и удалённых проверок.

## Steps

1. [x] **Обновить `.gitignore` и проверить исключения.**
   - files: `.gitignore`
   - Добавить `.kotlin/`, `app/src/main/jniLibs/` и корневые pre-existing артефакты: `/attach.mkv`, `/cover*.mp4`, `/cover*.mkv`, `/cover*.jpg`, `/hdr10*`, `/spher_test.mp4`. Сохранить явное разигнорирование `app/src/test/screenshots/`.
   - verify: `git check-ignore -q .kotlin/ && git check-ignore -q app/src/main/jniLibs/arm64-v8a/libffmpeg.so && git check-ignore -q attach.mkv && git check-ignore -q cover_av1.mp4 && git check-ignore -q cover.jpg && git check-ignore -q hdr10.mp4 && git check-ignore -q spher_test.mp4 && test -z "$(git ls-files --others --exclude-standard | grep -E '(^|/)(jniLibs|\.kotlin)|^attach\.mkv$|^cover|^hdr10|^spher_test\.mp4$' || true)"` → exit 0, вывода нет.

2. [x] **Добавить `LICENSE` (MIT) и синхронизировать документы о лицензиях.**
   - files: `LICENSE` (новый), `docs/licenses.md`, `AGENTS.md`
   - Создать стандартный текст MIT License с `Copyright (c) 2026 RandoTeam`. В `docs/licenses.md` в начало добавить раздел «Лицензия исходного кода проекта»: MIT, ссылка `[LICENSE](../LICENSE)`, уточнение, что сторонние компоненты (включая LGPL libheif/libde265/LibRaw/FFmpeg) остаются под своими лицензиями и обязательствами ниже. В `AGENTS.md` §5 добавить строку о MIT для исходников проекта; запрет GPL и требования к сторонним компонентам не ослаблять.
   - verify: `test -s LICENSE && rg -q '^MIT License$' LICENSE && rg -q '^Copyright \(c\) 2026 RandoTeam$' LICENSE && rg -q '\[LICENSE\]\(\.\./LICENSE\)' docs/licenses.md && rg -q 'MIT' AGENTS.md` → exit 0.

3. [x] **Подготовить `docs/images/` и `docs/images/README.md`.**
   - files: `docs/images/00-icon-preview.png`, `docs/images/01-onboarding.png`, `docs/images/02-access-setup.png`, `docs/images/03-home-light.png`, `docs/images/04-home-dark.png`, `docs/images/05-home-english.png`, `docs/images/06-library-selection.png`, `docs/images/07-library-tablet-two-pane.png`, `docs/images/08-layout-panel.png`, `docs/images/09-features-blocked.png`, `docs/images/10-progress-paused.png`, `docs/images/11-result-completed.png`, `docs/images/12-history-partial.png`, `docs/images/13-cleanup-dialog.png`, `docs/images/14-compare-shutter.png`, `docs/images/15-compare-metrics.png`, `docs/images/16-soc-panel.png`, `docs/images/17-licenses.png`, `docs/images/18-home-tablet.png`, `docs/images/19-home-large-font.png`, `docs/images/README.md`
   - Скопировать без изменения исходных эталонов по точному соответствию:

     | `docs/images/` | Источник |
     |---|---|
     | `00-icon-preview.png` | `design/icon/preview.png` |
     | `01-onboarding.png` | `app/src/test/screenshots/dev.randoteam.shrink.AccessScreensScreenshotTest.onboardingLightPhone.png` |
     | `02-access-setup.png` | `app/src/test/screenshots/dev.randoteam.shrink.AccessScreensScreenshotTest.accessSetupLightPhone.png` |
     | `03-home-light.png` | `app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.homeLightPhone.png` |
     | `04-home-dark.png` | `app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.homeDarkPhone.png` |
     | `05-home-english.png` | `app/src/test/screenshots/dev.randoteam.shrink.LocalizationRoborazziTest.homeLightPhoneEnglish.png` |
     | `06-library-selection.png` | `app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.libraryLoadedWithSelectionLightPhone.png` |
     | `07-library-tablet-two-pane.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResponsiveRoborazziTest.libraryTabletTwoPaneLight.png` |
     | `08-layout-panel.png` | `app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.layoutPanelTabletLight.png` |
     | `09-features-blocked.png` | `app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.featurePanelBlockedLightPhone.png` |
     | `10-progress-paused.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResultHistoryScreenshotTest.progressPausedLightPhone.png` |
     | `11-result-completed.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResultHistoryScreenshotTest.resultCompletedLightPhone.png` |
     | `12-history-partial.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResultHistoryScreenshotTest.historyPartiallyCompletedDarkPhone.png` |
     | `13-cleanup-dialog.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResultHistoryScreenshotTest.cleanupDialogLightPhone.png` |
     | `14-compare-shutter.png` | `app/src/test/screenshots/dev.randoteam.shrink.CompareScreenshotTest.photoCompareShutterZoomLightPhone.png` |
     | `15-compare-metrics.png` | `app/src/test/screenshots/dev.randoteam.shrink.CompareScreenshotTest.metricsPanelDarkPhone.png` |
     | `16-soc-panel.png` | `app/src/test/screenshots/dev.randoteam.shrink.ThermalSocScreenshotTest.socPanelEliteLightPhone.png` |
     | `17-licenses.png` | `app/src/test/screenshots/dev.randoteam.shrink.LicensesScreenshotTest.licensesLightPhone.png` |
     | `18-home-tablet.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResponsiveRoborazziTest.home1280Light.png` |
     | `19-home-large-font.png` | `app/src/test/screenshots/dev.randoteam.shrink.ResponsiveRoborazziTest.home360LargeFont200.png` |

   - Создать `docs/images/README.md`: таблица «файл → исходный Roborazzi-эталон → что показано», пометка «это базовые Roborazzi/Robolectric-эталоны, не снимки с физического устройства», команда обновления `./gradlew :app:verifyRoborazziDebug` и ссылка на `../../README.md`.
   - verify: `test "$(find docs/images -maxdepth 1 -type f -name '*.png' | wc -l)" -eq 20 && test "$(du -sk docs/images | awk '{print $1}')" -le 10240 && test -s docs/images/README.md && python3 -c 'import pathlib; fs=sorted(pathlib.Path("docs/images").glob("*.png")); assert len(fs)==20 and all(f.stat().st_size>0 and f.read_bytes()[:8]==b"\x89PNG\r\n\x1a\n" for f in fs); print("IMAGES OK")'` → `IMAGES OK`, exit 0.

4. [x] **Добавить `scripts/check-readme-links.py`.**
   - files: `scripts/check-readme-links.py`
   - Python 3 stdlib-only: принимать список markdown-файлов; находить ссылки `[...](...)` и HTML `<img src="...">`; пропускать `http://`, `https://`, `mailto:`, `#`-якоря; для локальных путей проверять существование и непустой размер; для `.png` — сигнатуру PNG; при передаче `README.md` и `README.en.md` проверять взаимные ссылки; печатать `README LINKS OK: N links checked` или завершаться с nonzero и понятной ошибкой.
   - verify: `python3 scripts/check-readme-links.py README.md docs/licenses.md docs/images/README.md` → `README LINKS OK`, exit 0.

5. [x] **Написать `README.md` (RU) и `README.en.md` (EN).**
   - files: `README.md`, `README.en.md`
   - Оформить оба README по единой структуре: переключатель языка вверху (`[English](README.en.md)` / `[Русский](README.md)`), ссылка на `https://github.com/RandoTeam/shrink`, статические shields.io-бейджи (Android 14–17, Kotlin/Compose, Rust/UniFFI, offline, MIT; без CI-бейджа), hero `docs/images/00-icon-preview.png`, краткое описание, «Возможности», сетка скриншотов (все 20 файлов `docs/images/*.png` с alt-текстами и подписями; явно «базовые Roborazzi-эталоны»), честная таблица форматов/дополнений (HEIC-выход `Unsupported`; gain map/анимации AVIF/JXL и Motion HEIC `Incompatible`; Preserve-блокировка), архитектура (`app/`, `core/`, `native/scripts`, `scripts/`, `docs/`, `design/icon/`, `.opencode/`), сборка (native host/Android, `build-android-core.sh`, Gradle, `verify-all.sh`, внешняя подпись `SHRINK_RELEASE_*`), статус проверки (193 Rust + 36 ignored, 102 unit, 37 Roborazzi PNG, 59 testcases: 58 passed + 1 skipped, lint 0, `RELEASE OK`, `RELEASE UI OK`, `verify-all.sh` PASS), честные ограничения (физический Snapdragon/6ч timeout/OEM-диалоги/Photo Picker `Assume`/HEIC-RAW env/реальные HDR10+/DV/HLG/VMAF `SKIPPED`/Coil-жесты), индекс документации (`docs/verification.md`, `docs/format-matrix.md`, `docs/features.md`, `docs/device-checklist.md`, `docs/android17-compliance.md`, `docs/licenses.md`, `docs/images/README.md`, `ROADMAP.md`, `CHANGELOG.md`, `AGENTS.md`) и раздел «Лицензия» (код MIT + `LICENSE`; сторонние LGPL/BSD/Apache в `docs/licenses.md`; FFmpeg без GPL). Убрать устаревшую фразу «commits/push не выполнялись» и не заявлять проверку на реальном устройстве.
   - verify: `python3 scripts/check-readme-links.py README.md README.en.md docs/licenses.md docs/images/README.md && ! rg -n 'TODO|TBD|FIXME|commits/push не выполнялись' README.md README.en.md && rg -q 'README\.en\.md' README.md && rg -q '\(README\.md\)' README.en.md && rg -q 'MIT' README.md && rg -q 'MIT' README.en.md && for f in docs/images/*.png; do rg -q "$(basename "$f")" README.md && rg -q "$(basename "$f")" README.en.md || exit 1; done && bash scripts/check-localization.sh` → `README LINKS OK`, `Localization OK`, exit 0.

6. [x] **Проверить аккаунт, git-автора, ветку и отсутствие remote.**
   - files: `.git/config` (локальная конфигурация, не коммитится)
   - Убедиться, что `gh api user --jq '.login'` возвращает `RandoTeam`. Заменить placeholder-автора на `RandoTeam` / `RandoTeam@users.noreply.github.com` (если пользователь до выполнения не указал другой авторский email). Привести unborn-ветку к `main` (`git branch -M main`; при необходимости для unborn-ветки — `git symbolic-ref HEAD refs/heads/main`). Убедиться, что remote отсутствует; если `origin` или `RandoTeam/shrink` уже существуют — остановиться и спросить пользователя.
   - verify: `test "$(gh api user --jq '.login')" = "RandoTeam" && test "$(git config user.name)" = "RandoTeam" && test "$(git config user.email)" = "RandoTeam@users.noreply.github.com" && test "$(git symbolic-ref --short HEAD)" = "main" && test -z "$(git remote)"` → exit 0.

7. [x] **Подготовить индекс и провести аудит будущего коммита.**
   - files: git index (без правок исходников)
   - Выполнить `git add -A`; проверить отсутствие forbidden-путей/бинарников, наличие обязательных новых и опорных файлов, отсутствие секретов и файлов >50 МиБ, чистоту whitespace новых/изменённых файлов. Полный `git diff --cached --check` по первому импорту показывает pre-existing trailing whitespace/CRLF в сгенерированном `shrink_ffi.kt`, `gradlew.bat` и части старых docs — эти файлы не переформатируются в рамках публикации, поэтому whitespace проверяется для изменённых/новых файлов.
   - verify:
     ```bash
     git add -A
     git diff --cached --check -- README.md README.en.md LICENSE docs/licenses.md docs/images/README.md scripts/check-readme-links.py .gitignore AGENTS.md .opencode/plans/2026-12-24-github-shrink-publication.md
     test -z "$(git diff --cached --name-only | grep -E '(^|/)(app/src/main/jniLibs|native/(src|prebuilt|host|build)|build|core/target|\.runtime|\.gradle|\.kotlin)/|^local\.properties$|^attach\.mkv$|^cover|^hdr10|^spher_test\.mp4$|\.(so|a|o|apk|aab|jks|keystore)$' || true)"
     for f in README.md README.en.md LICENSE docs/licenses.md docs/images/00-icon-preview.png docs/images/19-home-large-font.png docs/images/README.md scripts/check-readme-links.py app/src/test/screenshots/dev.randoteam.shrink.UiScreensScreenshotTest.homeLightPhone.png app/src/androidTest/assets/fixtures/hdr10.mp4 app/src/main/assets/estimate-calibration.json native/versions.lock core/Cargo.lock .opencode/plans/2026-12-23-shrink-android-media-converter.md; do git diff --cached --name-only | grep -Fxq "$f" || { echo "MISSING $f"; exit 1; }; done
     test -z "$(git diff --cached --name-only -z | xargs -0 rg -l 'gho_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----' 2>/dev/null || true)"
     test -z "$(git diff --cached --name-only | while IFS= read -r f; do [ -f "$f" ] || continue; [ "$(stat -c%s "$f")" -gt 52428800 ] && echo "$f"; done)"
     git diff --cached --stat | tail -1
     ```
     → все проверки exit 0, forbidden/MISSING/секреты/большие файлы отсутствуют; в выводе — итоговая статистика индекса.

8. [x] **Сделать root initial-коммит в `main` (служебный коммит плана допускается).**
   - files: коммит
   - `git commit -m "Initial release: Shrink 0.1.0"`; проверить автора, наличие root-коммита и отсутствие тега/лишних ссылок. Последующие обновления чекбоксов плана можно фиксировать отдельными служебными коммитами (`docs: update publication plan progress`, финальный `docs: finalize publication plan`) без force-push и переписывания истории.
   - verify: `test "$(git rev-list --count HEAD)" -ge 1 && test "$(git log --reverse --format='%s' | head -1)" = "Initial release: Shrink 0.1.0" && test "$(git log -1 --format='%an <%ae>')" = "RandoTeam <RandoTeam@users.noreply.github.com>" && test -z "$(git status --porcelain)" && git log --reverse --format='%H %s'` → root-коммит `Initial release: Shrink 0.1.0`, автор `RandoTeam`, рабочее дерево чистое.

9. [x] **Создать публичный GitHub-репозиторий и запушить `main`.**
   - files: GitHub repository `RandoTeam/shrink`, локальный remote `origin`
   - Сначала проверить, что `RandoTeam/shrink` не существует и `origin` отсутствует. Создать с точным описанием и push:
     ```bash
     gh repo create RandoTeam/shrink --public \
       --description "Shrink — локальный конвертер фото и видео для Android: JPEG XL/AVIF/WebP/JPEG/PNG и AV1 (Rust + Kotlin/Compose, без сети)" \
       --source=. --remote=origin --push
     gh repo edit RandoTeam/shrink \
       --add-topic android --add-topic kotlin --add-topic jetpack-compose \
       --add-topic rust --add-topic uniffi --add-topic ffmpeg --add-topic av1 \
       --add-topic jpeg-xl --add-topic media-converter --add-topic offline --add-topic android-17
     ```
     Если создание/ push завершилось ошибкой — не делать force-push и не перезаписывать существующий репозиторий; остановиться и сообщить.
   - verify: `test "$(gh repo view RandoTeam/shrink --json visibility --jq .visibility)" = "PUBLIC" && test "$(gh repo view RandoTeam/shrink --json defaultBranchRef --jq .defaultBranchRef.name)" = "main" && test "$(git ls-remote origin refs/heads/main | awk '{print $1}')" = "$(git rev-parse HEAD)" && git remote -v && gh repo view RandoTeam/shrink --json url,description,repositoryTopics` → `PUBLIC`, `main`, SHA совпадает, `origin` указывает на `RandoTeam/shrink`, topics присутствуют.

10. [x] **Финальный аудит опубликованного репозитория и отчёт.**
    - files: отчёт в ответе; временный список `/tmp/opencode/shrink-remote-tree.txt`
    - Проверить удалённое дерево, наличие README RU/EN, LICENSE, 20 PNG, скрипта проверки; отсутствие запрещённых путей и секретов; статус плана v11 не изменён; собрать метаданные для отчёта.
    - verify:
      ```bash
      git fetch origin
      git ls-tree -r --name-only origin/main > /tmp/opencode/shrink-remote-tree.txt
      test -z "$(grep -E '(^|/)(app/src/main/jniLibs|native/(src|prebuilt|host|build)|build|core/target|\.runtime|\.gradle|\.kotlin)/|^local\.properties$|^attach\.mkv$|^cover|^hdr10|^spher_test\.mp4$|\.(so|a|o|apk|aab|jks|keystore)$' /tmp/opencode/shrink-remote-tree.txt || true)"
      for f in README.md README.en.md LICENSE docs/images/00-icon-preview.png docs/images/19-home-large-font.png docs/images/README.md scripts/check-readme-links.py; do gh api "repos/RandoTeam/shrink/contents/$f" --jq '.path' | grep -Fxq "$f" || exit 1; done
      test "$(gh api repos/RandoTeam/shrink/contents/docs/images --jq '[.[] | select(.name | endswith(".png"))] | length')" -eq 20
      gh api repos/RandoTeam/shrink --jq '{size_kb: .size, default_branch: .default_branch, visibility: .visibility, html_url: .html_url}'
      rg -n '^status: ' .opencode/plans/2026-12-23-shrink-android-media-converter.md
      git status --porcelain
      bash scripts/check-localization.sh
      ```
      → forbidden-пути отсутствуют, все обязательные файлы и 20 PNG есть, видимость `public`, ветка `main`, v11 остаётся `status: awaiting approval`, статус чистый, `Localization OK`. `bash scripts/check-docs.sh` выполняется отдельно: до одобрения v11 фиксируется ожидаемый `PLAN not approved`; после отдельного одобрения v11 — `Docs OK (27 files, 5 ADR)`. В отчёт включить URL, SHA, число файлов из `/tmp/opencode/shrink-remote-tree.txt`, размер репозитория и перечень исключений.

## Verification

```bash
# 1. Исключения
git check-ignore -q .kotlin/ && git check-ignore -q app/src/main/jniLibs/arm64-v8a/libffmpeg.so && git check-ignore -q attach.mkv && git check-ignore -q cover_av1.mp4 && git check-ignore -q hdr10.mp4 && git check-ignore -q spher_test.mp4
test -z "$(git ls-files --others --exclude-standard | grep -E '(^|/)(jniLibs|\.kotlin)|^attach\.mkv$|^cover|^hdr10|^spher_test\.mp4$' || true)"

# 2. Лицензии и изображения
test -s LICENSE && rg -q '^MIT License$' LICENSE
python3 scripts/check-readme-links.py README.md README.en.md docs/licenses.md docs/images/README.md   # README LINKS OK
test "$(find docs/images -maxdepth 1 -type f -name '*.png' | wc -l)" -eq 20
bash scripts/check-localization.sh   # Localization OK

# 3. Коммит и публикация
git log --reverse --format='%H %s'   # root: "Initial release: Shrink 0.1.0" (+ служебные коммиты плана)
git log -1 --format='%H%n%an <%ae>%n%s'
git status --porcelain                 # пусто
git ls-remote origin refs/heads/main   # равен git rev-parse HEAD
gh repo view RandoTeam/shrink --json visibility,url,defaultBranchRef,description,repositoryTopics   # PUBLIC, main

# 4. Удалённое дерево
git ls-tree -r --name-only origin/main | grep -E '(^|/)(jniLibs|native/(src|prebuilt|host|build)|build|core/target|\.runtime|\.gradle|\.kotlin)/|^attach\.mkv$|^cover|^hdr10|^spher_test\.mp4$|\.(so|a|o|apk|aab|jks|keystore)$' || true   # пусто
gh api repos/RandoTeam/shrink/contents/docs/images --jq '[.[] | select(.name | endswith(".png"))] | length'   # 20
gh api repos/RandoTeam/shrink --jq '{size_kb: .size, default_branch: .default_branch, visibility: .visibility, html_url: .html_url}'
rg -n '^status: ' .opencode/plans/2026-12-23-shrink-android-media-converter.md   # awaiting approval (не менять без отдельного решения)

# 5. Ожидаемое состояние check-docs
bash scripts/check-docs.sh || true   # до approval v11: "PLAN not approved"; после отдельного approval: "Docs OK (27 files, 5 ADR)"
```

## Risks

- **Публичное раскрытие лишнего** — в рабочем дереве есть `jniLibs` (203 МБ), native-исходники/prebuilt, pre-existing тестовые медиа и возможные локальные артефакты. Защита: шаг 1 (`.gitignore`), шаг 7 (аудит индекса), шаг 10 (аудит `origin/main`); при обнаружении запрещённого файла до push остановиться и сообщить.
- **Секреты/подпись** — keystore в `/tmp/opencode`, не в репозитории; `.env*`, `local.properties`, `*.jks`, `*.keystore` игнорируются; шаг 7 сканирует staged-содержимое на `gho_`, `github_pat_`, приватные ключи. Реальные релизные пароли в README/документацию не попадают.
- **Автор коммита** — сейчас локально указан placeholder `Shrink Dev <dev@shrink.local>`; шаг 6 заменяет его на `RandoTeam <RandoTeam@users.noreply.github.com>`. Если нужен другой авторский email/имя — пользователь должен сообщить до выполнения, иначе коммит будет с GitHub noreply.
- **Сломанные ссылки/скриншоты** — README RU/EN ссылается на 20 `docs/images/*.png` и документы; шаг 4/5 проверяет все локальные ссылки и использование каждого изображения. Внешние shields.io-бейджи проверяются только визуально на GitHub; локальный чекер их пропускает.
- **Скриншоты не с устройства** — 20 PNG — Roborazzi/Robolectric-эталоны; README и `docs/images/README.md` явно это указывают и не выдают их за снимки физического устройства. Ручной чек-лист `docs/device-checklist.md` остаётся в силе.
- **MIT и сторонние LGPL** — MIT применяется к исходному коду проекта, но не отменяет LGPL/BSD/Apache-обязательства для libheif/libde265/LibRaw/FFmpeg и др.; `docs/licenses.md` и README явно разделяют эти уровни, FFmpeg остаётся без GPL-флагов.
- **Конфликт имени/remote** — перед шагом 9 проверяется отсутствие `RandoTeam/shrink` и `origin`; при существовании остановиться. Ошибка `gh repo create`/push не исправляется force-push/rewrite; повторный push — только после проверки состояния и запроса пользователя.
- **История/ветка** — коммитов ранее не было; создаётся ровно один initial-коммит в `main`; теги, releases, GitHub Actions и Pages не создаются. Push в `RandoTeam/shrink` — явное разрешение пользователя на эту публикацию, а не общее разрешение на будущие push.
- **Статус плана v11** — остаётся `awaiting approval`; `check-docs.sh` до отдельного одобрения ожидаемо печатает `PLAN not approved`. Не менять статус v11 молча; после отдельного одобрения вернуть `status: approved` и получить `Docs OK (27 files, 5 ADR)`.
- **Размер репозитория** — 37 Roborazzi-эталонов + 20 `docs/images` + фикстуры занимают несколько МБ; `jniLibs`/native-исходники не коммитятся. Если в индексе появится файл >50 МиБ, шаг 7 остановит публикацию до выяснения.

## Approval

status: approved

> Ревизия v2 одобрена пользователем 2026-12-24 для выполнения публикации; план v11 остаётся `awaiting approval` до отдельного решения.
