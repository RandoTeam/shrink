# Дизайн-система (основа, уточняется на шагах 21, 33, 39–40)

## Философия

- Минимализм и тишина вокруг контента: интерфейс — инструмент, главный герой — медиатека, прогресс и экономия места.
- Material 3 Expressive: крупные выразительные заголовки, плавные формы, тональные поверхности, динамический цвет (Material You) с брендовой палитрой по умолчанию.
- Тема: системная / светлая / тёмная; light/dark токены; динамический цвет на Android 12+; базовая палитра — «графит + изумруд сжатия» (рабочие имена).

## Токены (черновик)

- **Цвет:** `primary` (действие/сжатие), `secondary` (акцент фильтра), `tertiary` (статусы сохранения), `error`, `surface`, `surfaceContainer` (карточки/листы), `outline`; все роли через `ColorScheme` Material 3, без хардкода hex в экранах.
- **Типографика:** `displaySmall` для чисел экономии/памяти, `headlineSmall`/`titleLarge` для экранов, `titleMedium` для секций, `bodyLarge` для списков, `labelLarge` для кнопок, `labelMedium` для счётчиков «N из M».
- **Форма:** `extraSmall 4dp`, `small 8dp`, `medium 12dp`, `large 16dp`, `extraLarge 28dp`; фото — 8–12dp, карточки — 16–24dp, modal-листы — 28dp сверху.
- **Отступы:** сетка 4dp: 4, 8, 12, 16, 24, 32; боковые поля 16dp телефон / 24dp планшет.
- **Движение:** `Motion.kt` — короткие easing-кривые M3 (emphasized/decelerated), длительности 150–450 мс; `reduce motion` уважается.

## Компоненты и состояния

- Карточки памяти/экономии, фильтр-чипы (выбран/не выбран/недоступен), сегментированные переключатели дополнений (Сохранить/Убрать, disabled при 0 файлов, предупреждение при несовместимости), панель выбора, bottom sheet настроек, баннеры ошибок/несовместимости, прогресс-бар с фазами и реальными fps/ETA.
- Состояния каждого элемента: hover/focus/pressed/disabled/loading/empty/error; light/dark; ширина 360, 600, 840, 1280+ dp.
- Доступность: WCAG AA-контраст, touch-target ≥48dp, TalkBack-семантики, шрифт до 200%, `reduce motion`.

## Иконка

- Минималистичный знак сжатия без текста, собирается в Blender (`design/icon/build_icon.py` + `.blend`): foreground 108dp safe zone, background, monochrome (themed icons), legacy mipmaps mdpi…xxxhdpi, Play 512; экспорт проверяется `design/icon/verify.py`.


## Реализация (2026-12-24, шаг 26)

- Токены: `ui/theme/Color.kt` (`ShrinkLightColorScheme`/`ShrinkDarkColorScheme` — графит + изумруд; dynamic color сохраняется в `ShrinkTheme`), `Type.kt` (`ShrinkTypography`: displaySmall/headlineSmall/titleLarge/titleMedium/bodyLarge/bodyMedium/labelLarge/labelMedium), `Shape.kt` (`ShrinkShapes` 4/8/12/16/28dp, `ShrinkSpacing` 4/8/12/16/24/32dp), `Motion.kt` (`ShrinkMotion`: FAST 150/MEDIUM 250/SLOW 400 мс, Emphasized/Decelerated/Standard easing, `reducedMotion`/`duration` по `ANIMATOR_DURATION_SCALE`).
- Тема: `ui/theme/Theme.kt` `ShrinkTheme(darkTheme, dynamicColor)`; `MainActivity` использует `enableEdgeToEdge()` и `ShrinkTheme` вместо ручного `MaterialTheme`.
- Компоненты: `ui/components/ShrinkComponents.kt` (`ShrinkCard`, `ShrinkSectionTitle`, `StorageMetricRow`, `StatusBadge` с семантикой).
- Roborazzi-эталоны: `DesignSystemScreenshotTest` (Robolectric `@GraphicsMode(NATIVE)`, `captureRoboImage`) — light/dark phone 360×640dp и light tablet 1280×800dp; эталоны в `app/src/test/screenshots/*.png` (3 PNG), `recordRoborazziDebug` → `verifyRoborazziDebug` проходит. Полный перенос всех экранов на новые компоненты/Edge-to-edge/WindowSizeClass/состояния loading/empty/error остаётся в шагах 27–45/47.


## Реализация G3 (2026-12-24, шаги 27/30–45/47)

- Компоненты/экраны: `ui/navigation`, `ui/onboarding`, `ui/home` (`HomeContent`/`StorageBar`/`LibraryBreakdown`),
  `ui/library` (`LibraryContent`/`FilterSheet`/`SelectionBar`/`SelectionBasket`), `ui/plan`
  (`EstimateSummary`/`FeaturePanel`/`FeatureRow`/`FeatureCompatibilityBanner`/settings panels),
  `ui/output` (`LayoutPanel`/`LayoutRulesEditor`/`FolderTreePreview`), `ui/settings`
  (`SettingsScreen`/`OutputFolderPicker`/`ThermalSettings`/`SocPanel`), `ui/progress`,
  `ui/result` (`ResultScreen`/`CleanupDialog`), `ui/history`, `ui/compare`
  (`PhotoCompare`/`VideoCompare`/`MetricsPanel`/`CompareScreen`), `ui/licenses/LicensesScreen`.
  Используются токены `ShrinkTheme`, `ShrinkSpacing`, `ShrinkTypography`, `ShrinkShapes`,
  `ShrinkCard`/`StorageMetricRow`/`StatusBadge`; Material3 chips/buttons/sliders, состояния
  loading/empty/error/disabled/confirm приведены на экранах библиотеки, плана, результата,
  истории, очистки, допусках и сравнении.
- Доступность: contentDescription/семантика для шторки/зума/сравнения, переключателей
  дополнений (включая disabled «файлов нет»), слайдеров мощности/температуры, кнопок
  очистки/подтверждения, чекбоксов выбора; `AccessibilitySemanticsTest` проверяет семантику,
  disabled/enabled и `ShrinkMotion.reducedMotion`/`duration`; `ResponsiveRoborazziTest` —
  360/768/1280dp light/dark + fontScale 200%. `ShrinkMotion` (FAST/MEDIUM/SLOW, easing)
  уважает системный `ANIMATOR_DURATION_SCALE`.
## Реализация G5.1–G5.2 (2026-12-24)

- **Локализация:** EN default (`res/values/strings.xml`) + полный RU (`res/values-ru/strings.xml`),
  673 строки; `AppText` читает актуальный `getString` из `ShrinkApplication`/`MainActivity`
  (EN default, RU для `ru`), `values-en` удалён; `scripts/check-localization.sh` проверяет
  отсутствие кириллических литералов в Kotlin, паритет/непустоту ключей и отсутствие
  кириллицы в EN; `LocalizationTest` (EN/RU, 673 ключа), `LocalizationRoborazziTest` —
  EN-эталон Home. Русские Roborazzi-эталоны сохранены с locale-qualifier `ru`.
- **Адаптивность:** `LibraryContent` на `BoxWithConstraints` ≥840dp показывает two-pane:
  список + отдельную панель `SelectionBasketContent` (320dp); `ShrinkApp` центрирует
  контент в max-width 960dp (1440dp для библиотеки); Home/Plan/Settings/Result/History/Compare
  читаемы на 360–1920dp и landscape. Roborazzi: 37 PNG — 360/768/1280/1920dp light/dark,
  landscape 640×360, two-pane 1280dp light/dark, fontScale 200%.
- **Движение:** `ShrinkApp` обёрнут в `SharedTransitionLayout` + `AnimatedContent`
  (`fade + slide`), duration из `ShrinkMotion.duration` (`ANIMATOR_DURATION_SCALE=0` → 0 мс);
  `sharedBounds` на контейнере экрана даёт shared-переход без ложной анимации при reduced motion.
- **Доступность:** `LocalMinimumInteractiveComponentSize = 48dp`, контраст текстовых пар
  light/dark ≥4.5:1 (`#00735A` для light primary), `AccessibilitySemanticsTest` проверяет
  контраст, touch-target (`touchBoundsInRoot` ≥48dp), семантику SoC/температуры/feature/compare/
  cleanup, two-pane-панель корзины; `ResponsiveRoborazziTest` расширен 1920dp/landscape/two-pane.
- **Честные границы:** instrumented-проверка реальной загрузки Coil-битмапов и сложных
  multitouch-жестов PhotoCompare остаётся ручным/частичным (Coil-путь проверяется E2E
  release UI и unit-тестами, семантика/клики — Robolectric); это не выдаётся за полный
  жест-тест на устройстве.
