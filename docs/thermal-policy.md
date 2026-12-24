# Температурная политика (шаг 21)

Пороги и автогистерезис считает Rust (`core/crates/shrink-pipeline/src/thermal.rs`);
Kotlin/UI получает статус и решения только через FFI (`set_thermal_policy`,
`thermal_event` → `CoreBridge.thermalStatus/resetThermalPolicy/thermalEvent`);
локальные дубли `ThermalConfig.autoDrop/effectiveResume/valid` удалены в шаге 25.1.

## Модель `ThermalPolicy`

| Поле | По умолчанию | Смысл |
|---|---:|---|
| `enabled` | `false` | Температурная пауза выключена по умолчанию |
| `stop_celsius` | 45 | Остановить новые файлы/заморозить активные при `temp >= stop` (30..=50) |
| `resume_override_enabled` | `false` | Ручной ползунок возобновления выключен |
| `resume_celsius` | 42 | Значение ручного ползунка (30..=50; при override обязан быть `< stop`) |

Валидация: `stop_celsius` и `resume_celsius` в 30..=50; при
`resume_override_enabled` — `resume_celsius < stop_celsius`. Иначе ошибка
`invalid_settings` (`ThermalError::{OutOfRange,ResumeNotBelowStop}`).

### Автогистерезис

`auto_hysteresis(stop)` — на сколько градусов должна остыть батарея:

| `stop_celsius` | 30..=36 | 37..=41 | 42..=46 | 47..=50 |
|---|---:|---:|---:|---:|
| Снижение | 1 °C | 2 °C | 3 °C | 5 °C |

`effective_resume_celsius = resume_celsius` при ручном override, иначе
`stop_celsius.saturating_sub(auto_hysteresis(stop_celsius))` (для `stop=30`
получается 29 °C — консервативно). Примеры: stop=33 → 32 °C; stop=45 → 42 °C;
stop=48 → 43 °C.

### Автомат решений (`decide(currently_thermal_paused, temp_tenths)`)

- `enabled=false` → всегда `stay` (ни паузы, ни возобновления);
- не на паузе и `temp_tenths >= stop*10` → `pause` (ставится `thermal_paused=true`,
  у активных заданий выставляется `thermal_hold=true`, новые фото не
  диспетчеризуются);
- на паузе и `temp_tenths <= resume*10` → `resume` (`thermal_paused=false`,
  `thermal_hold=false`; если была пользовательская пауза, `user_paused` не
  снимается и `resumed=false`);
- между порогами → `stay` (гистерезис: не дёргается у порога).

Температура приходит в десятых долях °C (`445` = 44,5 °C); формат для UI —
`format_temperature` → `44.5 °C`. На Android источник — `BatteryManager.EXTRA_TEMPERATURE`
(`Engine.currentBatteryTempTenths`, допустимый диапазон 100..700 десятых;
`null` = датчик недоступен → температурный лимит не применяется, флаг
`temp_unavailable` в `PhotoFlowDecision`).

## FFI и UI

- `set_thermal_policy(policy_json)` валидирует политику, сохраняет глобальную
  политику, сбрасывает `thermal_paused` при `enabled=false`, снимает залипший
  `thermal_hold` у нетерминальных заданий и возвращает
  `{thermal_policy, effective_resume_celsius, thermal_paused, changed_job_ids}`.
- `thermal_event(temp_tenths)` применяет `decide` к текущему состоянию, обновляет
  `thermal_paused`/`thermal_hold`, рассылает события и возвращает
  `{decision: pause|resume|stay, thermal_temp_c, thermal_paused, effective_resume_celsius, changed_job_ids}`.
- `CoreBridge.thermalStatus(cfg)` возвращает `valid`, `resumeCelsius` (из Rust
  `effective_resume_celsius`) и ошибку; `resetThermalPolicy` при старте задания
  сбрасывает залипшую температурную паузу (сначала применяет политику с
  `enabled=false`, затем целевую). `ConversionService.checkThermal` вызывает
  `thermalEvent(tempTenths)` и использует `paused` из ответа Rust вместо
  локального гистерезиса.
- Пользовательская пауза и `thermal_hold` независимы: `pause_user`/`thermal_event`
  не снимают чужой флаг (`JobManifest::resume_user`/`set_thermal_hold`).

## Проверка

- `cargo test -p shrink-pipeline thermal`: `default_policy_is_off_auto_with_disabled_manual_slider`,
  `auto_hysteresis_table_for_all_stop_values`, `auto_mode_covers_all_ranges`,
  `manual_resume_validation_and_override`, `decision_boundaries_and_hysteresis`,
  `disabled_policy_never_pauses_or_resumes`, `format_temperature_one_decimal`.
- FFI: `shrink-ffi` тесты `control_thermal_policy_validation`,
  `control_thermal_and_user_pause_independence`, `control_thermal_event_pause_stay_resume`,
  `control_start_job_with_disabled_thermal_policy_clears_stale_hold`.
- Android: `CoreSmokeTest` (`coreBridgeRulesAndProbeFeatures`: auto stop=33 → 32 °C,
  invalid manual 45/45 → `valid=false`, `jobControlPauseResumeThermalPower`).
  Отдельный `ThermalControlTest` с fake `BatteryTemperatureSource` и
  `PauseResumeE2ETest` — шаги 40–41 (пока не написаны; на реальном устройстве
  ручной чек-лист `docs/device-checklist.md`).

## Честные границы

- Реальный Rust-раннер заданий (39.1) ещё не владеет FFmpeg-процессами: до него
  `ConversionService` сам вызывает `SIGSTOP`/`SIGCONT` по `thermal_paused` из
  `thermalEvent`; `set_thermal_policy`/`thermal_event` работают на уровне
  control-контура и событий.
- На эмуляторе/устройстве без датчика температуры (`raw` вне 100..700 или
  отсутствует) температурный лимит честно не применяется (`temp_unavailable`),
  а не имитируется.
- Глобальная политика в FFI — одна на процесс; на устройстве при смене настроек
  UI вызывает `set_thermal_policy`, что применяется и к активным заданиям
  (ожидаемое поведение; пользовательская пауза не сбрасывается).


## Реализация G3 (2026-12-24)

- Источник температуры — `data/power/BatteryTemperatureSource.kt`: `AndroidBatteryTemperatureSource`
  читает sticky `ACTION_BATTERY_CHANGED` → `BatteryManager.EXTRA_TEMPERATURE` (десятые °C,
  100..700), иначе возвращает `TemperatureReading.Unavailable(reason)`. Публичного
  `BatteryManager.BATTERY_PROPERTY_TEMPERATURE` в Android SDK (compileSdk 37) нет — план v8
  ссылался на несуществующее свойство; используется единственный публичный источник
  (sticky broadcast), без магических чисел/рефлексии; недоступность честно показывается в
  настройках/прогрессе (`ConversionSnapshot.tempNote`) и не подменяется температурой.
- `ThermalMonitor` регистрирует `BroadcastReceiver` `ACTION_BATTERY_CHANGED` в FGS на время
  задания и опрашивает источник с интервалом ≤5 с (`effectivePollIntervalMs`, clamp 100..5000),
  снимает приёмник/останавливает поток в `stop()`. `ThermalController` вызывает
  `CoreBridge.resetThermalPolicy`/`thermalStatus`/`thermalEvent` (Rust-решения pause/stay/resume),
  `Unavailable` → `lastNote`, без выдуманных порогов. `ConversionService` использует
  `ThermalMonitor`/`ThermalController`, передаёт `tempNote` в UI.
- UI: `ui/settings/ThermalSettings.kt` (обёртка с FFI + `ThermalSettingsContent` для Roborazzi:
  валидный/невалидный ручной порог, доступный/недоступный сенсор). Тесты:
  `ThermalSocUnitTest` (форматирование, sysfs, `ThermalMonitor` clamp/Unavailable),
  `ThermalControlTest` instrumented (реальные Rust pause/stay/resume через fake-источник,
  clamp, честный Unavailable), Roborazzi `ThermalSocScreenshotTest`.
- Ограничение: реальный нагрев/охлаждение батареи и OEM-поведение проверяются на физическом
  устройстве (`docs/device-checklist.md`); на эмуляторе датчик может быть недоступен —
  это честное состояние, а не ошибка.
