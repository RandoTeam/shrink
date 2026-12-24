# Уведомления, foreground-сервис, очередь и история заданий (шаги 39/42)

## FGS и уведомления

- `ConversionService` запускается только явным действием (`startForegroundService`) и сразу вызывает
  `startForeground(NOTIF_ID, notification, FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING)`;
  манифест объявляет `FOREGROUND_SERVICE`/`FOREGROUND_SERVICE_MEDIA_PROCESSING` и
  `foregroundServiceType="mediaProcessing"`. При исчерпании лимита 6 ч за 24 ч
  переопределён `onTimeout(startId, fgsType)`: задание отменяется, причина `fgs_timeout`
  фиксируется в истории, сервис останавливается (`stopSelf(startId)`). Реальное ожидание
  6 ч не выполнялось (проверены компиляция/переходы и ручной чек-лист).
- `ConversionNotifier` (`service/ConversionNotifier.kt`) создаёт канал `conversion_progress`
  с `IMPORTANCE_LOW`, `setSound(null, null)`, `enableVibration(false)` — без звука и вибрации.
  Прогресс-уведомление использует `setProgress(100, percent, false)`, `setOngoing(true)`,
  `setOnlyAlertOnce(true)`, действия «Пауза»/«Продолжить» и «Отмена» (`PendingIntent.getService`,
  `FLAG_IMMUTABLE`). Троттлинг уведомлений — 500 мс (`shouldEmit(now, force)`), изменения
  паузы/отмены идут с `force=true`. Итоговое уведомление (`FINAL_ID`, `setAutoCancel(true)`,
  не ongoing) публикуется после `stopForeground(STOP_FOREGROUND_REMOVE)`, прогресс-уведомление
  снимается.
- Без `POST_NOTIFICATIONS` FGS и конвертация продолжают работать; экран доступов/FGS-статус
  объясняет, что прогресс виден в приложении (уведомление не показывается). Разрешение
  запрашивается только по нажатию на экране доступов/настройках.
- `WakeLock` (`PARTIAL_WAKE_LOCK`, тег `shrink:conversion`, таймаут 6 ч) берётся на время
  задания и освобождается в `finishJob`/`onDestroy`. Настройка «только при зарядке»
  (`AppSettings.chargingOnly`) проверяет sticky `ACTION_BATTERY_CHANGED` (статус
  charging/full/plugged) до копирования входов; без зарядки задание завершается понятной
  ошибкой `invalid`-уровня, исходники/результаты не трогаются.

## Очередь заданий (G5.4: персистентная)

- `data/db/JobQueueEntity`/`JobQueueDao` (Room v3) + `ConversionPlanJson` + `JobQueueRepository`
  сериализуют полный `ConversionPlan` (entries с URI/companionUris, photo/video settings,
  AppSettings/thermal/layout/policies) и хранят FIFO-очередь в Room. Очередь переживает
  смерть процесса; при следующем `ACTION_START` сервис забирает восстановленный план
  первым, а новый ставит в очередь. `ConversionService` при `ACTION_START` во время
  активного задания пишет план в Room (`queuedJobs` в `ConversionSnapshot` и уведомлении),
  `ACTION_CANCEL` очищает очередь, `finishJob` автоматически запускает следующий план
  (переход без ложного `finished=true`), сохраняя историю каждого задания. Повреждённая
  строка JSON пропускается, не блокируя очередь.
- `ServiceQueue<T>` остаётся потокобезопасной FIFO-утилитой и покрыта unit-тестом
  `ServiceProgressUnitTest`; персистентная очередь покрыта `PersistentJobQueueTest`
  (round-trip JSON, переживание закрытия БД, пропуск повреждённой строки) и
  `ServiceQueueE2ETest` (два `ACTION_START`: второе задание стартует после первого,
  обе записи `completed`; восстановление плана, лежащего только в Room, при `ConversionState.plan=null`).
- `onTimeout(startId, fgsType)`: помечает `timedOut`, отменяет текущий job, очищает
  очередь и staging, синхронно записывает в историю причину `fgs_timeout` и сообщение о
  6-часовом лимите, затем `stopSelf(startId)`. `ServiceTimeoutTest` (Robolectric)
  проверяет запись истории, очистку staging/каталога задания, очистку очереди и
  `stopSelf`; реальный 6-часовой таймаут остаётся ручным пунктом G5.8.

## Прогресс

- `ProgressAggregator` (`service/ProgressAggregator.kt`) взвешивает доли элементов поровну,
  общий процент — среднее долей, всегда `0..100`; до финализации потолок `99`, после
  финализации/всех терминальных состояний `100`. События Rust (`ProgressListener`) дают
  пофайловый прогресс/состояния; UI-процент ограничивается агрегатором и `min(event, agg)`.
  Юнит-тест `aggregatorWeightsFractionsAndNeverExceedsHundred`.

## Room-история и восстановление

- `data/db/JobHistoryEntity`/`JobHistoryDao` (Room v2) хранят задание: `jobId`, время,
  статус (`running|completed|partially_completed|cancelled|failed|interrupted`), счётчики
  успешных/ошибок/отменённых, `beforeBytes`/`savedBytes`, прогноз
  (`predictedLow/Expected/HighBytes`), выбранные кодек/контейнер, причину паузы/остановки
  (`user`, `thermal`, `process_killed`, `fgs_timeout`, `service_destroyed`), сообщение и
  JSON элементов (имя, путь, размеры, состояние, ошибка, `outputUri`, `outputBytes`).
- Сервис пишет запись `running` в начале `executeJob`, обновляет прогноз после
  `estimateSelection` и финализирует запись в `finally` (`JobHistoryRepository.recordFinish`)
  до `finishJob`. При старте UI/сервиса, если задание не выполняется в текущем процессе,
  `recoverInterrupted()` помечает оставшиеся `running` записи как `interrupted` с причиной
  `process_killed`, а `StagingCleanup.cleanStaging()` удаляет `cacheDir/jobs/*` и файлы
  `.shrink-part*`. Активное задание в этом же процессе не трогается
  (`recoverInterruptedIfStale(runningNow = true)`).
- `HistoryScreen` (`ui/history/HistoryScreen.kt`) читает Room в `Dispatchers.IO`, даёт
  фильтры по статусу и поиск по имени/папке/jobId, показывает факт vs прогноз, причины
  паузы/остановки, пути/URI результата, кнопки «Открыть»/«Поделиться» (Intent с
  `FLAG_GRANT_READ_URI_PERMISSION`), «Повторить проблемные» (выбирает failed/interrupted/
  cancelled файлы в библиотеке и открывает план) и удаление только записи истории.
  Пустые/ошибочные состояния и Roborazzi-эталон — `ResultHistoryScreenshotTest`.
- `ResultScreen` показывает факт vs прогноз Rust, повторы проблемных файлов, открыть/поделиться,
  диалог удаления исходников (`CleanupDialog`, шаг 43) и переход к сравнению (шаг 44).

## Проверка

- `./gradlew :app:testDebugUnitTest`: `JobHistoryRepositoryTest` (запись/прогноз/фильтры/повтор/
  `interrupted`/JSON/очистка staging), `PersistentJobQueueTest`, `ServiceTimeoutTest`,
  `ServiceProgressUnitTest` (агрегатор ≤100, очередь, тихий канал/троттлинг/действия/итог).
- Instrumented API 37: `NotificationInstrumentedTest` (реальный сервис, тихий канал,
  прогресс-уведомление с действиями и итоговое уведомление), `ServiceQueueE2ETest`
  (персистентная очередь и авто-старт), `PauseResumeE2ETest` (пауза/продолжение/отмена +
  история `user`/`cancelled`), `PhotoConversionE2ETest`/`VideoConversionE2ETest`
  (история `completed` с прогнозом и выходами), `FullFlowE2ETest`.

## Честные границы

- Системный лимит 6 ч `onTimeout` и поведение при отзыве `POST_NOTIFICATIONS` на реальном
  устройстве остаются пунктами ручного чек-листа (`docs/device-checklist.md`); эмулятор
  не ждёт 6 ч. Персистентная очередь, восстановление из Room и таймаут-имитация закрыты
  тестами; реальный FGS-таймаут и OEM-поведение — G5.8.
- Room-история живёт локально; при удалении приложения/очистке данных история и кэш
  удаляются системой. Открытие результата/шаринг зависят от установленных приложений —
  при их отсутствии показывается понятное сообщение, а не ложный успех.
