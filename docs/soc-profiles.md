# SoC-профили Snapdragon 8 Elite / 8 Gen 3 (шаг 22)

Детекция, топология ядер, план потоков и тюнинг SVT-AV1 — в
`core/crates/shrink-pipeline/src/soc.rs`; Kotlin вызывает FFI
`resolve_soc_profile`/`detect_soc_profile` через `CoreBridge.resolveSoc`
(локальный дубль `Engine.detectSocProfile`/`maxPhotoWorkers` удалён в шаге 25.1).
`scripts/benchmark-device.sh` — заготовка для замера на реальном устройстве;
`docs/device-checklist.md` — ручной чек-лист.

## Профили и детекция (allowlist)

| Профиль (`serde`) | Когда | Рекомендуемая мощность | Макс. фото-воркеров |
|---|---|---|---:|
| `snapdragon8_elite` | `soc_model`/`hardware` содержит `sm8750`, `sm8750p`, `Snapdragon 8 Elite`; `board`/`hardware` содержит токен `sun` | `fast` (ступень 4) | `min(6, N)` |
| `snapdragon8_gen3` | `sm8650`, `sm8650p`, `Snapdragon 8 Gen 3`; токен `pineapple` | `balanced` (ступень 3) | `min(4, N)` |
| `generic` | всё остальное (включая эмулятор `goldfish`/`ranchu`, `SM8550`/`kalama`, слово `sunny`) | `balanced` | `min(4, N)` |

Неизвестный SoC никогда не угадывается: только явный allowlist; эмулятор —
`generic`. `SocInfo` (`soc_model`, `hardware`, `board`, `manufacturer`,
`logical_cores`, `max_freq_khz`, `capacities`) формируется на Android из
`Build.SOC_MODEL`/`HARDWARE`/`BOARD`/`MANUFACTURER`, числа ядер и `data/soc/SocInfoReader`:
`/sys/devices/system/cpu/cpu*/cpufreq/cpuinfo_max_freq`, `cpu_capacity` (или `topology/cpu_capacity`), `online` (cpulist); при недоступности — пустые списки + честные заметки в SocPanel.

## Топология и план потоков

`core_topology(info, profile)` сортирует ядра по score (`capacity*1000 + freq_khz/1000`,
иначе по частоте, иначе по индексу) и классифицирует:
- **Elite**: Prime = 2 самых мощных (при N≥8; иначе min(2,N)), Performance = остальные,
  Efficiency = пусто (нет little-кластера);
- **Gen 3**: Prime = 1 (Cortex-X4), Efficiency = 2 (Cortex-A520), Performance = 5 (A720);
- **Generic**: все ядра в Performance, Prime/Efficiency пусты.

`thread_plan(info, profile)` строит `ThreadPlan { profile, logical_cores, levels[5] }`,
где для каждой ступени мощности:
- `threads = threads_for_cores(mode, N)`;
- `photo_cores` — `threads` самых лёгких ядер (по возрастанию score); для Maximum —
  все ядра;
- `video_cores` — для Economy/Light самые лёгкие `threads`; для Balanced/Fast —
  big-ядра (без efficiency) в пределах `threads`, иначе все; для Maximum — все.

`resolve_soc_profile(soc_info_json)` возвращает `{info, profile, tuning, thread_plan}`:
`tuning` = `{profile, display_name, recommended_power_mode, max_photo_workers, is_big_little}`;
`detect_soc_profile(soc_info_json)` — только строку профиля.

## Тюнинг кодека и affinity

- `SvtAv1Tuning { lp, pin, tile_columns?, tile_rows? }`: для SoC-профилей
  (`Snapdragon8Gen3`/`Elite`) `shrink-video` добавляет `-svtav1-params
  lp=<threads>:pin=1`, `tile-columns=1` при ширине ≥2560, `tile-rows=1` при
  высоте ≥1440; для `Generic` параметры не добавляются (проверенное поведение
  не меняется). `SvtAv1Tuning::param_string()` используется в тестах.
- `shrink-exec::ManagedProcess::apply_affinity(&[cpu])` — best-effort
  `sched_setaffinity` только своего дочернего PID; при `EPERM` возвращает
  `Ok(false)` (`affinity_applied=false`), без падения. Пока не вызывается из
  оркестратора (шаг 39.1); фото-воркеры используют `threads_per_worker` из flow.
- `CellBroadcast`/… не используются; сетевых вызовов нет.

## Проверка

- `cargo test -p shrink-pipeline soc_profile`: детекция Elite/Gen3/Generic,
  топология, `thread_plan`, `SvtAv1Tuning`, границы.
- `cargo test -p shrink-video -- --ignored soc_tuning`: host-тесты
  `soc_tuning_adds_lp_pin_tiles_only_for_soc_profiles` (unit) и
  `soc_profile_params_work_on_real_encoder` (реальный FFmpeg/SVT-AV1 с
  профилем Elite, 3840×2160, 4 потока → валидный AV1; входит в `test-video-matrix.sh`).
- FFI: `shrink-ffi` тесты `resolve_soc_profile`/`detect_soc_profile`;
  `CoreSmokeTest` (`coreBridgeRulesAndProbeFeatures` — на эмуляторе `generic`).
- `docs/device-checklist.md` — ручной прогон на реальном Snapdragon 8 Gen 3/Elite.

## Честные границы

- На host/эмуляторе профили проверены только синтетическими `SocInfo` (unit) и
  реальным FFmpeg-кодированием с `soc_profile=Snapdragon8Elite` (host-тест);
  **на реальном Snapdragon-устройстве не проверено** (устройств нет в окружении).
- Sysfs-топология (`max_freq_khz`, `capacities`) на Android пока не читается:
  классификация ядер для реального устройства будет по индексам, пока шаг 41+
  не добавит чтение `/sys/devices/system/cpu/*`; `resolve_soc_profile` готов
  принимать эти поля.
- `apply_affinity` из оркестратора и `docs/device-checklist.md` заполняются
  после шагов 39.1/41; `scripts/benchmark-device.sh` без подключённого ADB-
  устройства честно печатает `SKIPPED: нет устройства` и не имитирует замеры.
- `SocProfile` в Kotlin (`Models.kt`) остаётся как enum-сериализация для
  моста; бизнес-решения (профиль, лимиты, тюнинг) — только в Rust.


## Реализация G3 (2026-12-24)

- `data/soc/SocInfoReader.kt` читает sysfs-частоты/capacity/online с fallback и заметками
  (юнит-тест на временном дереве + реальные чтения на эмуляторе); `MemoryProbe` читает
  `ActivityManager.MemoryInfo.availMem`/`lowMemory` и `MainActivity.onTrimMemory` передаёт
  уровень в `MemoryProbe.noteTrim`; `CoreBridge.resolveSoc()` возвращает полный
  `SocResolution` (`displayName`, `recommendedPowerMode`, `maxPhotoWorkers`, `isBigLittle`,
  `threadLevels[5]`, `maxFreqKhz`, `capacities`, `onlineCores`, `notes`).
- `ui/settings/SocPanel.kt`: SoC-профиль, рекомендация Rust с кнопкой применения ступени,
  частоты/capacity/план потоков/affinity-примечание, `PhotoFlowDecision` live (лимиты
  CPU/RAM/темп/SoC/очередь, ограничивающий фактор), RAM/trim/датчик температуры.
  `SocPanelContent` покрыт Roborazzi (`ThermalSocScreenshotTest`: Elite и Generic/Unavailable).
- Тесты: `SocProfileTest` (Rust Elite/Gen3/Generic allowlist, `max_photo_workers`, 5 уровней,
  эмулятор → generic), `ResourceInputsTest` (RAM/onTrimMemory/5 ступеней/flow с fake RAM и
  `smart_off`/`ram`), `SocTuningE2ETest` (синтетические профили + реальное AV1-кодирование
  на Android с `soc_profile=snapdragon8_elite` и `generic` через FFI `convert_video`),
  `SmartPhotoFlowE2ETest` (fake RAM/темп → 4/1/0/1/6 воркеров; реальный сервис на 6 фото:
  smart on workers=min(cores,4), smart off workers=1, active≤workers, limitReason из Rust).
- Ограничения: реальный Snapdragon 8 Gen 3/Elite и `/proc`-бюджет потоков на физическом
  устройстве не проверены (эмулятор Generic, `benchmark-device.sh` без устройства печатает
  `SKIPPED`); `apply_affinity` остаётся best-effort в раннере/ручном чек-листе.
