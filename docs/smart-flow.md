# Умный поток фото (шаг 23)

Расчёт параллелизма фото из CPU/мощности, RAM, температуры, SoC и очереди —
чистая функция `core/crates/shrink-pipeline/src/flow.rs::compute_photo_flow`;
Kotlin вызывает FFI `compute_photo_flow` (и алиас `photo_flow`/`photoFlow`) через
`CoreBridge.photoFlow`; локальный дубль `Engine.computePhotoFlow` удалён в шаге 25.1.

## Вход (`PhotoFlowInput`)

| Поле | По умолчанию | Смысл |
|---|---:|---|
| `smart_enabled` | `true` | умный режим; `false` → ровно 1 воркер и все потоки ему |
| `power_mode` | `balanced` | 5 ступеней (`docs/power-modes.md`), бюджет потоков |
| `logical_cores` | `1` (в FFI валидация ≥1) | логические ядра устройства |
| `available_ram_bytes` | `Some(4 ГиБ)` | доступная RAM (`ActivityManager.MemoryInfo.availMem`); `None` → RAM-лимит 1 + `ram_insufficient` |
| `current_temp_tenths` | `None` | температура батареи в десятых °C; `None` → без температурного лимита + `temp_unavailable` |
| `thermal_policy` | `ThermalPolicy::default()` (выкл) | пороги/гистерезис (`docs/thermal-policy.md`) |
| `thermal_paused` | `false` | температурная (или пользовательская) пауза диспетчеризации |
| `soc_profile` | `generic` | лимит воркеров (`docs/soc-profiles.md`) |
| `queued_photos` | `1` | число фото в очереди |
| `worker_cost` | `{bytes_per_pixel: 8.0, fixed_bytes: 64 МиБ, pixels: 0}` | оценка RAM на воркер; `serde(default)` — Kotlin передаёт только `pixels` (макс. пиксели фото в очереди) |

Константы: `RAM_BUDGET_PERCENT=60`, `RAM_RESERVE_BYTES=128 МиБ`,
`MIN_WORKER_BYTES=32 МиБ`.

## Формулы

- `cpu_limit = power_mode.threads_for_cores(cores)`;
- `ram_limit`: `usable = avail*60% − 128 МиБ`, `per_worker = max(bytes_per_pixel*pixels + fixed_bytes, 32 МиБ)`;
  `raw = usable / per_worker`; `ram_limit = min(raw, cores).max(1)`;
  `ram_insufficient = usable < per_worker`; при `pixels=0` или `available_ram=None` — лимит 1;
  `bytes_per_pixel` не конечный/≤0 → санитизация к 10.0;
- `temp_limit`: если температура есть, `headroom = clamp((stop − temp) / (stop − resume), 0..1)`
  (при `span<=0`: 1 если temp<stop иначе 0), `temp_limit = max(1, floor(cpu_limit * (0.25 + 0.75*headroom)))`;
  если температуры нет — `temp_limit = cpu_limit`;
- `soc_limit = profile.max_photo_workers(cores)` (Generic/Gen3 ≤4, Elite ≤6);
- `queue_limit = queued_photos`;
- `thermal_blocked = thermal_paused || (thermal_policy.enabled && temp != null && temp >= stop*10)`;
- **workers**:
  - `thermal_blocked` → `0` (`limiting_factor = thermal_pause`);
  - `queued_photos == 0` → `0` (`empty_queue`);
  - `!smart_enabled` → `1` (`smart_off`);
  - иначе `min(cpu_limit, ram_limit, temp_limit, soc_limit, queue_limit)` в `1..=cores`,
    `limiting_factor` — первый достигший минимум фактор (`cpu|ram|temperature|soc|queue`);
- `threads_per_worker`: при `workers <= 1` — весь `cpu_limit`, иначе `max(1, cpu_limit / workers)`.

`PhotoFlowDecision` содержит `workers`, `threads_per_worker`, все лимиты,
`limiting_factor`, `ram_insufficient`, `temp_unavailable`, `thermal_paused`,
`queued_photos`, снимок входов `inputs_snapshot` и человекочитаемый `reason`
(«Ограничение CPU/RAM/температуры/SoC-профиля…», «В очереди только …», «Температурная пауза: …», «Умный многопоточный режим выключен…»).
Запущенные воркеры при уменьшении лимита не убиваются — лимит действует на
новые запуски.

## Проверка

- `cargo test -p shrink-pipeline smart_flow`: табличные тесты (`balanced_mode_temp35_generic_gives_four_workers`,
  `smart_off_forces_one_worker_and_full_threads`,
  `thermal_pause_blocks_new_workers_even_when_smart_off`,
  `temperature_headroom_reduces_workers_smoothly`,
  `missing_temperature_uses_no_thermal_limit_and_flags_it`,
  `power_maximum_and_soc_caps_elite6_gen3_4`, `ram_limit_math_and_unknown_or_insufficient`,
  `queue_and_empty_cases`, `power_mode_economy_gives_single_worker`,
  `non_finite_cost_is_sanitized_and_does_not_panic`) и proptest-инварианты
  (`invariants_hold`, `more_ram_never_reduces_workers`).
- FFI: `shrink-ffi` тесты `flow_*`/`photo_flow` (валидация `logical_cores=0`,
  `thermal_policy`, JSON-контракт; алиас `photo_flow` — шаг 25.1).
- Android: `CoreSmokeTest` (`coreBridgeRulesAndProbeFeatures`: 8 ядер, 4 ГиБ,
  6 фото, 12 Мпикс, Generic → `workers=4`, `threads_per_worker=1`);
  `SmartPhotoFlowE2ETest` (fake RAM/temp, реальный `PhotoWorkerPool`) — шаги 40–41,
  ожидает Rust-раннер 39.1.
- `docs/power-modes.md` — бюджет потоков; `docs/thermal-policy.md` — пороги;
  `docs/soc-profiles.md` — лимиты воркеров.

## Честные границы

- В FFI-контракте `worker_cost.bytes_per_pixel` по умолчанию 8.0 (общее значение
  для всех фото-кодеков); прежний Kotlin выбирал 10 для JXL/AVIF и 6 для
  остальных — это бизнес-правило перенесено в Rust-дефолт, а не дублируется в
  Kotlin. Если понадобится кодек-зависимость, она должна быть добавлена в
  `PhotoFlowInput` на стороне Rust/раннера, а не в Kotlin.
- Реальный параллельный `PhotoWorkerPool` на Rust (ограничение воркеров,
  `threads_per_worker`, пересчёт при температуре/паузе, события `active_workers`)
  — шаг 39.1; сейчас Android `ConversionService` использует пул
  `Executors.newFixedThreadPool(min(6, cores))` и вызывает `CoreBridge.photoFlow`
  для расчёта `workers`/`threadsPerWorker` перед запуском фото.
- `SmartPhotoFlowE2ETest` с fake RAM/temp и проверкой `active_workers ≤ workers`
  на эмуляторе API 37 — шаг 41; до него поведение подтверждено Rust unit/proptest,
  FFI и Android smoke-тестом.


## Реализация G3 (2026-12-24)

- Реальный сервис вызывает `CoreBridge.startConversionJob` → `start_job` с
  `photo_flow_input` (cores, `ActivityManager.MemoryInfo.availMem`, температура из
  `ThermalMonitor` или `null`, `max_pixels` выбранных фото, фактические `queued_photos`,
  `soc_profile` из `CoreBridge.resolveSoc()`), Rust считает `workers/threads_per_worker` и
  лимиты; сервис/раннер соблюдают `workers`, `smart_photo_parallelism`, активные фото ≤
  workers, события `active_workers`/`limitReason` попадают в `ConversionSnapshot`.
- `SmartPhotoFlowE2ETest` (API 37): fake-входы (8 ядер, 4 ГиБ, 6 фото 12 Мп, температура
  350) → 4 воркера; `smart_off` → 1 воркер (`smart_off`); `thermal_paused` → 0
  (`thermal_pause`); RAM=1 байт → 1 (`ram`); power=1 → 1 (`cpu`); Elite → 6 (`soc`).
  Реальный сервис на 6 PNG: при `smartPhoto=true` workers = min(cores,4) (на эмуляторе
  проверено active≤workers и limitReason Rust), при `smartPhoto=false` workers=1; решения
  сохраняются в Room-истории/снапшоте. `ResourceInputsTest` проверяет RAM/trim и монотонность
  5 ступеней; `PowerModeE2ETest` — реальные видео-задания power=1/5 с бюджетом потоков
  `1`/`cores` в `limitReason`.
- Ограничение: на реальном устройстве `ActivityManager.MemoryInfo`/температура/`onTrimMemory`
  зависят от OEM; ручной чек-лист в `docs/device-checklist.md`.
