# Пауза и возобновление (шаг 20)

Точная пауза того же дочернего FFmpeg-процесса: `SIGSTOP` замораживает процесс
целиком, `SIGCONT` продолжает с того же места без перезапуска и потери staging-файла.

## Уровни реализации

| Уровень | Файлы | Что делает |
|---|---|---|
| Процесс | `core/crates/shrink-exec/src/process.rs` (`ManagedProcess`) | `spawn` без shell, `pid()`, `pause()` → `SIGSTOP`, `resume()` → `SIGCONT`, `cancel()` → kill только своего PID, `wait_until_stopped`/`is_stopped_in_proc` (`/proc/<pid>/stat` состояние `T`), `apply_affinity` (best-effort `sched_setaffinity`, EPERM → `false`), `Drop` добивает незавершённый дочерний процесс. |
| Состояния | `core/crates/shrink-pipeline/src/job.rs`, `progress.rs` | `ItemState::{Pending,Analyzing,Converting,Verifying,Publishing,Paused,Succeeded,Failed,Cancelled,Interrupted}`; `JobState::{Queued,Running,Paused,Completed,PartiallyCompleted,Cancelled,Failed}`; `PauseReason::{User,Thermal}`; `JobItem.pre_pause_state` (фаза для точного продолжения); независимые флаги `JobManifest.user_paused` и `thermal_hold`; `pause_item`/`resume_item`/`pause_user`/`resume_user`/`set_thermal_hold`; `mark_interrupted` при смерти процесса перезапускает активные/приостановленные и сохраняет `Pending`/`Succeeded`; `PartiallyCompleted` терминален для пауз/термо-флага. |
| FFI control | `core/crates/shrink-ffi/src/control.rs` | `start_job`, `pause_job`, `resume_job`, `pause_all`, `resume_all`, `cancel_job`, `set_power_mode`, `set_thermal_policy`, `thermal_event`, `job_manifest`, `job_snapshot`, `list_jobs`; события `JobEvent` (`overall_percent`, `paused`, `pause_reason`, `resumed`, `flow_decision`, ...). Снятие пользовательской паузы при активной температурной не даёт `resumed=true`; `cancel_job` очищает флаги пауз и помечает элементы `cancelled`. |
| Kotlin-сервис | `ConversionService.kt`, `Engine.RunningTool` | До реального Rust-раннера (39.1) сервис владеет FFmpeg-процессами: `SIGSTOP`/`SIGCONT` через `android.os.Process.sendSignal(pid, 19/18)`, отмена `destroy()`/`destroyForcibly()`, прогресс из `-progress pipe:1`, состояния в `ConversionState`, уведомление с кнопками Пауза/Продолжить/Отмена. Бизнес-решения (потоки, температура, лимиты потока фото) сервис получает из Rust через `CoreBridge`. |
| Прогресс | `shrink-video::FfmpegProgress`, `shrink-pipeline::ProgressThrottle` | Парсинг `out_time_us/frame/speed/progress=end`; события не чаще `min_interval_ms`, смены состояния/финализация проходят всегда; `progress` клампится 0..1; `overall_percent` считает завершённые + активные, пауза не завершает файл (≤99 до финализации, 100 только при всех терминальных). |

## Что проверено

- `cargo test -p shrink-pipeline pause` — состояния/паузы (`user_pause_freezes_active_and_resume_continues_same_phase`,
  `thermal_hold_does_not_clear_user_pause_and_vice_versa`, `cancel_clears_pause_flags_and_marks_cancelled`,
  `mark_interrupted_restarts_active_and_paused_but_keeps_pending_and_succeeded`,
  `partial_completion_is_terminal_for_pause_and_thermal_hold`, `ProgressThrottle`/`ProgressEvent`).
- `cargo test -p shrink-video -- --ignored pause_resume` (`matrix::tests::pause_resume_continues_same_process_without_restart`,
  включён в `scripts/test-video-matrix.sh` → `VIDEO MATRIX OK`): реальный FFmpeg-процесс
  (8 с, 640×360, SVT-AV1), пауза после ≥1 с прогресса, `wait_until_stopped`/`T` в
  `/proc/<pid>/stat`, staging-файл не растёт 1,2 с, `SIGCONT` — **тот же PID**,
  результат валиден и проходит `verify_video_output` (ffprobe).
- FFI: `shrink-ffi` тесты `control_*` (пауза/возобновление, независимость
  user_paused/thermal_hold, отмена, `overall_percent` с paused/finalized).

## Честные границы и следующие шаги

- `start_job` в FFI пока **управляющий контур**: создаёт манифест и события, но
  не запускает FFmpeg-процессы и не останавливает PID (реальный Rust-раннер с
  `SIGSTOP`/`SIGCONT`, staging `.shrink-part`, очисткой, событиями прогресса —
  шаг 39.1; после него Android E2E `PauseResumeE2ETest` — шаг 40/41).
- Android-тест `PauseResumeE2ETest` (реальный сервис на эмуляторе API 37) пока
  не написан; сервис проверен только smoke `CoreSmokeTest` (FFI control) и
  ручным/shadow-прогоном более ранних шагов. При смерти процесса Android-система
  может убить замороженный SIGSTOP процесс: предусмотрены FGS `mediaProcessing`
  + `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` + wakelock/`Interrupted` (перезапуск
  файла с нуля) — подтверждение на устройстве в ручном чек-листе.
- Поведение на паузе: активный FFmpeg не пишет новые данные в staging; при
  отмене/ошибке `.shrink-part`/staging-каталог удаляются вызывающей стороной
  (`ConversionService` удаляет staging-каталоги; Rust — в 39.1).


## Реализация G3 (2026-12-24)

- `ConversionService` переключён на реальный Rust-раннер `start_job`; `Engine.photoArgs/videoArgs/runTool`
  и `RunningTool` удалены (`rg` пуст). Сервис получает события `ProgressListener`, опрашивает
  `jobSnapshot`, отправляет `pause_job`/`resume_job`/`cancel_job`, применяет `thermal_event`,
  агрегирует прогресс (`ProgressAggregator`, ≤100) и публикует результаты в MediaStore/SAF.
- Android E2E `PauseResumeE2ETest` (эмулятор API 37): реальный долгий MP4→AV1, пауза
  переводит дочерний FFmpeg в состояние `T` (`/proc/<pid>/stat`), процент не растёт 1.5 с,
  staging не увеличивается, тот же PID после `SIGCONT` не в `T` и задание завершается `completed`
  с сохранённым `pauseReason=user` в истории; отмена убивает процесс, очищает staging и
  помечает историю `cancelled` без outputUri. `PhotoPauseQueueE2ETest`: 3 фото AVIF при
  1 воркере — пауза останавливает диспетчеризацию (pending≥2 не запускаются, новых успехов
  нет), resume завершает все 3.
- `ThermalControlTest` подтверждает независимость/переходы Rust thermal pause/stay/resume и
  честный `Unavailable`; `NotificationInstrumentedTest` — реальное FGS-уведомление.
- Ограничение: `convert_photo` — потоковая функция без отдельного PID, поэтому активный
  фото-файл не замораживается `SIGSTOP` (он завершает текущую конвертацию, но публикация/
  финализация удерживается паузой); это явно отражено в UI-прогрессе и тесте. Реальный
  Snapdragon/6-часовой FGS timeout — ручной чек-лист.
