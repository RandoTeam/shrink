# Async и конкурентность

## Модель

- `async fn` — ленивый `Future`; ничего не выполняется до `.await`/исполнителя.
- Исполнитель (tokio) опрашивает futures; блокирующие вызовы (файлы, CPU, FFmpeg) — в `tokio::task::spawn_blocking` или отдельный пул.
- `Send`/`Sync`: future должен быть `Send` для `tokio::spawn`; не держите `MutexGuard`/`RefCell`-заимствования через `.await`.

```rust
let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
let permit = sem.clone().acquire_owned().await?;
tokio::task::spawn_blocking(move || encode_blocking(&job, &permit))
    .await??;
```

## Каналы и отмена

- `tokio::sync::mpsc` — события прогресса; `broadcast` — несколько подписчиков; `watch` — последнее состояние; `oneshot` — ответ.
- Отмена: `tokio_util::sync::CancellationToken` (или `AtomicBool` + канал), проверяйте в циклах и в `select!`.
- `tokio::select!` — гонка между работой и отменой; следите, чтобы операции были cancel-safe (не теряли частично записанные данные).
- Не блокируйте executor: `std::thread::sleep`/`std::process::Command` в async — только через `spawn_blocking`.

## Потоки и разделяемые данные

- `Arc<T>` для общего владения; `Arc<Mutex<T>>` — короткие критичные секции без `.await`; `RwLock` — если чтений сильно больше.
- `parking_lot`, `dashmap`, `crossbeam` — по необходимости; не добавляйте без причины.
- `std::thread::scope` — для короткоживущих параллельных CPU-задач без `'static`.
- Атомики: `AtomicBool`/`AtomicU64` c `Ordering::Relaxed/Acquire/Release`; по умолчанию `SeqCst` только если сомневаетесь.

## Прогресс и ошибки задач

- Задача возвращает `Result<T, E>`; ошибки не проглатывайте (`JoinHandle` тоже возвращает `Result`).
- Throttle прогресса (например, не чаще 10 раз/с), чтобы не забивать UI/канал.
- Ограничивайте параллелизм семафором и учитывайте CPU/термополитику Android.
