# Базовые изображения и скриншоты Shrink

Это **базовые Roborazzi/Robolectric-эталоны** интерфейса приложения, а не снимки
с физического устройства. Они показывают основные экраны, темы, локализации,
адаптивную компоновку и состояния, которые проверяются автоматическими
скриншот-тестами. Руководство по ручной проверке на реальном устройстве — в
[device-checklist.md](../device-checklist.md).

Обновить эталоны после изменения UI:

```bash
./gradlew :app:verifyRoborazziDebug
```

Исходные PNG лежат в `app/src/test/screenshots/`; файлы в `docs/images/`
являются их копиями с понятными именами для `README.md` (RU), `README.en.md`
(EN) и [README.md](../../README.md).

| Файл | Исходный Roborazzi-эталон | Что показано |
|---|---|---|
| `00-icon-preview.png` | `design/icon/preview.png` | Иконка приложения (Blender-сцена) |
| `01-onboarding.png` | `dev.randoteam.shrink.AccessScreensScreenshotTest.onboardingLightPhone.png` | Онбординг, светлая тема |
| `02-access-setup.png` | `dev.randoteam.shrink.AccessScreensScreenshotTest.accessSetupLightPhone.png` | Настройка доступов |
| `03-home-light.png` | `dev.randoteam.shrink.UiScreensScreenshotTest.homeLightPhone.png` | Главный экран, светлая тема |
| `04-home-dark.png` | `dev.randoteam.shrink.UiScreensScreenshotTest.homeDarkPhone.png` | Главный экран, тёмная тема |
| `05-home-english.png` | `dev.randoteam.shrink.LocalizationRoborazziTest.homeLightPhoneEnglish.png` | Английская локаль |
| `06-library-selection.png` | `dev.randoteam.shrink.UiScreensScreenshotTest.libraryLoadedWithSelectionLightPhone.png` | Библиотека с выбранными файлами |
| `07-library-tablet-two-pane.png` | `dev.randoteam.shrink.ResponsiveRoborazziTest.libraryTabletTwoPaneLight.png` | Планшетная two-pane компоновка библиотеки |
| `08-layout-panel.png` | `dev.randoteam.shrink.UiScreensScreenshotTest.layoutPanelTabletLight.png` | Панель раскладки результата |
| `09-features-blocked.png` | `dev.randoteam.shrink.UiScreensScreenshotTest.featurePanelBlockedLightPhone.png` | Блокировка несовместимых дополнений при Preserve |
| `10-progress-paused.png` | `dev.randoteam.shrink.ResultHistoryScreenshotTest.progressPausedLightPhone.png` | Прогресс конвертации на паузе |
| `11-result-completed.png` | `dev.randoteam.shrink.ResultHistoryScreenshotTest.resultCompletedLightPhone.png` | Завершённый результат |
| `12-history-partial.png` | `dev.randoteam.shrink.ResultHistoryScreenshotTest.historyPartiallyCompletedDarkPhone.png` | История с частичным завершением, тёмная тема |
| `13-cleanup-dialog.png` | `dev.randoteam.shrink.ResultHistoryScreenshotTest.cleanupDialogLightPhone.png` | Диалог безопасного удаления исходников |
| `14-compare-shutter.png` | `dev.randoteam.shrink.CompareScreenshotTest.photoCompareShutterZoomLightPhone.png` | Сравнение «до/после»: шторка и зум |
| `15-compare-metrics.png` | `dev.randoteam.shrink.CompareScreenshotTest.metricsPanelDarkPhone.png` | Метрики качества, тёмная тема |
| `16-soc-panel.png` | `dev.randoteam.shrink.ThermalSocScreenshotTest.socPanelEliteLightPhone.png` | Панель SoC и рекомендаций |
| `17-licenses.png` | `dev.randoteam.shrink.LicensesScreenshotTest.licensesLightPhone.png` | Экран лицензий |
| `18-home-tablet.png` | `dev.randoteam.shrink.ResponsiveRoborazziTest.home1280Light.png` | Широкая/планшетная компоновка главного экрана |
| `19-home-large-font.png` | `dev.randoteam.shrink.ResponsiveRoborazziTest.home360LargeFont200.png` | Увеличенный шрифт 200% |
