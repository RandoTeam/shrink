# Ступени мощности и бюджет потоков (шаг 19)

Источник истины — `core/crates/shrink-pipeline/src/power.rs` (`PowerMode`,
`threads_for_cores`, `threads_table`) и `scheduler.rs` (`RunPolicy`, `Scheduler`);
Kotlin получает значения только через FFI `power_threads`/`power_threads_table`
(в приложении — `CoreBridge.powerThreads`, дубль `threadsForPower` удалён в шаге 25.1).

## Пять ступеней

| Ступень (`PowerMode`) | № | Потоки при N логических ядрах | Заголовок UI |
|---|---:|---|---|
| `economy` | 1 | `1` | Экономный |
| `light` | 2 | `max(2, round(N/4))`, в пределах `1..=N` | Лёгкий |
| `balanced` (по умолчанию) | 3 | `max(L2 + 1, round(N/2))`, в пределах `1..=N` | Сбалансированный |
| `fast` | 4 | `max(L3 + 1, round(3N/4))`, в пределах `1..=N` | Быстрый |
| `maximum` | 5 | `N` | Максимум |

Примеры `power_threads_table`: 8 ядер → `[1, 2, 4, 6, 8]`, 12 → `[1, 3, 6, 9, 12]`,
6 → `[1, 2, 3, 5, 6]`, 16 → `[1, 4, 8, 12, 16]`; при 0 ядер — `[1, 1, 1, 1, 1]`
(минимум 1). Ступень применяется **к следующему файлу/заданию**: `set_power_mode`
(`FFI`) обновляет `RunPolicy.power_mode` активных заданий и шлёт событие
«применится к следующему файлу», не убивая уже запущенный FFmpeg.

## Как бюджет попадает в FFmpeg

`shrink-video::build_video_args` добавляет (без shell):
`-threads <T>`, `-filter_threads <T>`, `-filter_complex_threads <T>`.
Для SVT-AV1 (`-c:v libsvtav1`) — `-svtav1-params`:
`lp=<T>:pin=1` (для SoC-профилей Snapdragon — см. `docs/soc-profiles.md`),
плюс `tile-columns=1` при ширине ≥2560, `tile-rows=1` при высоте ≥1440;
film grain — `film-grain=...:film-grain-denoise=...`; для `libaom-av1` —
`-cpu-used`, `-row-mt 1` (и `-threads T`). Фото-конвейер передаёт `threads` в
FFmpeg-путь `shrink-image`; умный поток фото распределяет `threads_per_worker`
(`docs/smart-flow.md`).

`RunPolicy` (валидируется в FFI `start_job`/`set_power_mode`):
`max_concurrency` 1..=8, `charging_only`, `min_battery_percent` 0..=100,
`max_fgs_minutes` 15..=360 (лимит FGS 6 ч), `power_mode`, `smart_photo_parallelism`.
`Scheduler` выбирает `Pending`-элементы при `allows_run(charging, battery_percent)`
(зарядка/порог батареи) и свободных слотах `available_slots(running)`.

## Проверка

- `cargo test -p shrink-pipeline power_mode` — табличные/граничные тесты
  (`table_for_common_core_counts`, `invariants_for_many_core_counts`,
  `invalid_mode_numbers_are_rejected_and_roundtrip`, `zero_cores_is_clamped_to_one`).
- `cargo test -p shrink-pipeline scheduler` — `RunPolicy`/`Scheduler` (зарядка/батарея/слоты).
- `cargo test -p shrink-pipeline power_mode && cargo test -p shrink-video -- --ignored power_threads`
  — проверка шага 19: `shrink-pipeline power_mode` → 2 passed (`power_mode_thread_budget_contract`,
  `power_mode_economy_gives_single_worker`); host-тест `power_threads`
  (`power_threads_encoder_workers_and_args_respect_budget`) → 1 passed: `-threads/-filter_threads/-filter_complex_threads 2`
  в аргументах, реальное кодирование libaom, потоки кодера ≤ бюджета (на host: `budget=2`, `max_encoder_tasks=2`;
  общий `/proc/<pid>/task` = 21 из-за фиксированного пула потоков системного FFmpeg 8 — см. примечание ниже).
- Android: `PowerModeE2ETest` (шаг 41, ожидает G3) — переключение 5 ступеней,
  бюджет потоков в активном задании, применение к следующему файлу; `CoreSmokeTest`
  `coreBridgeRulesAndProbeFeatures` проверяет `CoreBridge.powerThreads(3,8)=4`, `(1,8)=1`.

## Честные границы

- FFmpeg/libsvtav1/libaom дополнительно создают служебные потоки (демуксер,
  декодер входа, фильтр-граф, внутренние воркеры); на host-машине с 12 ядрами
  фактическое число задач процесса может превышать `T` из-за внутренних пулов
  FFmpeg/SVT-AV1 даже при `-threads T`. Ограничение `lp=T` у SVT и `-threads T`
  у libaom действует на кодер; измерение «≤ бюджета» относится к потокам
  кодирования и проверяется на устройстве в `PowerModeE2ETest`/benchmark.
- Реальный Rust-раннер, применяющий `RunPolicy`/`Scheduler` к очереди и
  выставляющий `apply_affinity` из `shrink-exec`, подключается в шаге 39.1;
  до него `ConversionService` (Kotlin) получает `power_threads` из Rust и
  передаёт `threads` в аргументы FFmpeg.
- Без реального Snapdragon-устройства профили SoC остаются `Generic`
  (`docs/soc-profiles.md`), Android-тесты `PowerModeE2ETest`/`ResourceInputsTest`
  отмечаются как «не проверено на устройстве» до шага 41.
