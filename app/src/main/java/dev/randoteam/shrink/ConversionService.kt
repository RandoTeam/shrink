package dev.randoteam.shrink

import android.app.ActivityManager
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.os.BatteryManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import dev.randoteam.shrink.core.ProgressListener
import dev.randoteam.shrink.data.db.JobHistoryEntity
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.HistoryItem
import dev.randoteam.shrink.data.jobs.HistoryRecord
import dev.randoteam.shrink.data.jobs.JobHistoryRepository
import dev.randoteam.shrink.data.jobs.JobQueueRepository
import dev.randoteam.shrink.data.jobs.StagingCleanup
import dev.randoteam.shrink.data.output.MediaStoreSink
import dev.randoteam.shrink.data.output.OutputDestination
import dev.randoteam.shrink.data.output.OutputLayoutPlanner
import dev.randoteam.shrink.data.output.SafSink
import dev.randoteam.shrink.data.power.AndroidBatteryTemperatureSource
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.data.power.ThermalController
import dev.randoteam.shrink.data.power.ThermalMonitor
import dev.randoteam.shrink.service.ConversionNotifier
import dev.randoteam.shrink.service.ProgressAggregator
import org.json.JSONObject
import java.io.File
import java.util.Collections
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * Foreground-сервис конвертации (шаги 25.1/33/37/39/39.1): запускает реальный Rust-раннер
 * `start_job` (фото/видео, `PhotoFlowDecision`, `SIGSTOP`/`SIGCONT`/cancel, прогресс),
 * получает события `ProgressListener`, публикует результаты в MediaStore/SAF, ведёт
 * Room-историю, агрегирует прогресс ≤100 и управляет FGS-уведомлением/WakeLock.
 * Аргументы FFmpeg и бизнес-правила в Kotlin не дублируются.
 */
class ConversionService : Service() {
    companion object {
        const val ACTION_START = "dev.randoteam.shrink.action.START"
        const val ACTION_PAUSE = "dev.randoteam.shrink.action.PAUSE"
        const val ACTION_RESUME = "dev.randoteam.shrink.action.RESUME"
        const val ACTION_CANCEL = "dev.randoteam.shrink.action.CANCEL"
        const val CHANNEL_ID = ConversionNotifier.CHANNEL_ID
        const val NOTIF_ID = ConversionNotifier.PROGRESS_ID
        const val FINAL_ID = ConversionNotifier.FINAL_ID
        private const val WAKE_LOCK_TIMEOUT_MS = 6 * 60 * 60 * 1000L
        const val PAUSE_REASON_FGS_TIMEOUT = "fgs_timeout"
        val FGS_TIMEOUT_MESSAGE =
            AppText.str(R.string.l10n_0001)
        private val TERMINAL_STATES = setOf("succeeded", "failed", "cancelled")
    }

    private val main = Handler(Looper.getMainLooper())
    private val itemPercent = ConcurrentHashMap<Long, Int>()
    private val itemStates = ConcurrentHashMap<Long, String>()
    private val itemErrors = ConcurrentHashMap<Long, String>()
    private val outputUris = ConcurrentHashMap<Long, String>()
    private val outputSizes = ConcurrentHashMap<Long, Long>()
    private val aggregator = ProgressAggregator()
    private val observedPauseReasons: MutableSet<String> = Collections.synchronizedSet(mutableSetOf())

    @Volatile private var worker: Thread? = null
    @Volatile private var currentJobId: String? = null
    @Volatile private var jobCancelled = false
    @Volatile private var userPaused = false
    @Volatile private var thermalHold = false
    @Volatile private var tempTenths: Int? = null
    @Volatile private var tempNote: String? = null
    @Volatile private var thermalMonitor: ThermalMonitor? = null
    private val thermalController = ThermalController()
    @Volatile private var resumeThresholdC: Int = 42
    @Volatile private var lastPercent = 0
    @Volatile private var running = false
    @Volatile private var lastLimitReason = ""
    @Volatile private var workersShown = 1
    @Volatile private var activeWorkers = 0
    @Volatile private var currentPlan: ConversionPlan? = null
    @Volatile private var finalMessage: String? = null
    @Volatile private var wakeLock: PowerManager.WakeLock? = null
    @Volatile private var timedOut = false
    @Volatile private var historyTimedOutJobId: String? = null
    private var totalItems = 0
    private val completedCounter = AtomicInteger(0)
    private val succeededCounter = AtomicInteger(0)
    private val failedCounter = AtomicInteger(0)
    private val cancelledCounter = AtomicInteger(0)
    private var savedBytes = 0L
    private var notifier: ConversionNotifier? = null
    private lateinit var historyDb: ShrinkDatabase
    private lateinit var historyRepo: JobHistoryRepository
    private lateinit var queueRepo: JobQueueRepository
    private var historyStarted: JobHistoryEntity? = null

    private val progressListener = object : ProgressListener {
        override fun onEvent(eventJson: String) {
            try {
                handleProgressEvent(JSONObject(eventJson))
            } catch (_: Exception) {
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        val n = ConversionNotifier(this).also { it.ensureChannel() }
        notifier = n
        historyDb = ShrinkDatabase.build(applicationContext)
        historyRepo = JobHistoryRepository(historyDb.jobHistoryDao())
        queueRepo = JobQueueRepository(historyDb.jobQueueDao())
        if (!ConversionState.state.value.running) {
            try {
                historyRepo.recoverInterrupted()
                StagingCleanup.cleanStaging(this)
            } catch (_: Exception) {
            }
        }
        // G5.4: очередь хранится в Room и уже доступна после смерти процесса; onCreate
        // подхватывает восстановленные планы через queueRepo, следующий ACTION_START
        // запускает их в FIFO-порядке (см. onStartCommand).
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> {
                val incoming = ConversionState.plan
                if (running) {
                    if (incoming != null) {
                        val queued = queueRepo.size() + 1
                        queueRepo.enqueue(incoming)
                        lastLimitReason = AppText.str(R.string.l10n_0002, queued)
                        publishState()
                        updateNotification(force = true)
                    }
                    return START_NOT_STICKY
                }
                // Восстановленная после смерти процесса очередь имеет приоритет (FIFO).
                val restored = queueRepo.poll()
                if (restored != null) {
                    if (incoming != null) queueRepo.enqueue(incoming)
                    launchPlan(restored)
                    return START_NOT_STICKY
                }
                val plan = incoming ?: run { stopSelf(); return START_NOT_STICKY }
                launchPlan(plan)
            }
            ACTION_PAUSE -> {
                if (running) {
                    userPaused = true
                    observedPauseReasons.add("user")
                    currentJobId?.let { id ->
                        val result = CoreBridge.pauseJob(id)
                        if (!result.ok && result.error != null) lastLimitReason = result.error
                    }
                    publishState()
                    updateNotification(force = true)
                }
            }
            ACTION_RESUME -> {
                if (running) {
                    userPaused = false
                    currentJobId?.let { id ->
                        val result = CoreBridge.resumeJob(id)
                        if (!result.ok && result.error != null) lastLimitReason = result.error
                    }
                    publishState()
                    updateNotification(force = true)
                }
            }
            ACTION_CANCEL -> {
                if (running) {
                    jobCancelled = true
                    queueRepo.clear()
                    currentJobId?.let { CoreBridge.cancelJob(it) }
                    publishState()
                    updateNotification(force = true)
                }
            }
        }
        return START_NOT_STICKY
    }

    private fun launchPlan(plan: ConversionPlan) {
        currentPlan = plan
        totalItems = plan.entries.size
        running = true
        resetState(plan)
        notifier?.resetThrottle()
        startForegroundWith(0)
        acquireWakeLock()
        worker = Thread({ runJob(plan) }, "shrink-converter").also { it.start() }
    }

    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        try {
            val pm = getSystemService(PowerManager::class.java)
            wakeLock = pm?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "shrink:conversion")?.apply {
                setReferenceCounted(false)
                acquire(WAKE_LOCK_TIMEOUT_MS)
            }
        } catch (_: Exception) {
            wakeLock = null
        }
    }

    private fun releaseWakeLock() {
        try {
            wakeLock?.let { if (it.isHeld) it.release() }
        } catch (_: Exception) {
        }
        wakeLock = null
    }

    private fun isCharging(): Boolean = try {
        val sticky = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val status = sticky?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
        val plugged = sticky?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0
        status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL || plugged != 0
    } catch (_: Exception) {
        false
    }

    private fun resetState(plan: ConversionPlan) {
        jobCancelled = false
        timedOut = false
        historyTimedOutJobId = null
        userPaused = false
        thermalHold = false
        observedPauseReasons.clear()
        lastPercent = 0
        activeWorkers = 0
        finalMessage = null
        currentJobId = null
        historyStarted = null
        itemPercent.clear()
        itemStates.clear()
        itemErrors.clear()
        outputUris.clear()
        outputSizes.clear()
        totalItems = plan.entries.size
        completedCounter.set(0)
        succeededCounter.set(0)
        failedCounter.set(0)
        cancelledCounter.set(0)
        savedBytes = 0L
        workersShown = 1
        lastLimitReason = ""
        aggregator.reset(plan.entries.map { it.id })
        thermalController.reset(plan.settings.thermal)
        val thermal = thermalController.status(plan.settings.thermal)
        resumeThresholdC = if (thermal.valid) thermal.resumeCelsius else plan.settings.thermal.resumeC
        tempNote = thermal.error
        ConversionState.reset(plan)
    }

    private fun hasPhotos(): Boolean = currentPlan?.entries?.any { it.kind == MediaKind.PHOTO } == true

    private fun contentIntent(): PendingIntent {
        val intent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra("open_progress", true)
        }
        return PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun actionIntent(action: String): PendingIntent {
        val intent = Intent(this, ConversionService::class.java).setAction(action)
        return PendingIntent.getService(this, action.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun notifText(percent: Int): String {
        val temp = tempTenths
        val queued = queueRepo.size()
        val suffix = if (queued > 0) AppText.str(R.string.l10n_0003, queued) else ""
        return when {
            thermalHold && temp != null -> AppText.str(R.string.l10n_0004, temp, resumeThresholdC, suffix)
            thermalHold -> AppText.str(R.string.l10n_0005, suffix)
            userPaused -> AppText.str(R.string.l10n_0006, percent, suffix)
            else -> AppText.str(R.string.l10n_0007, completedCounter, totalItems, percent) +
                (if (workersShown > 1) AppText.str(R.string.l10n_0008, workersShown) else "") + suffix
        }
    }

    private fun buildNotification(percent: Int): Notification {
        val title = AppText.str(R.string.l10n_0009, minOf(completedCounter.get() + 1, totalItems.coerceAtLeast(1)), totalItems)
        val paused = userPaused || thermalHold
        return (notifier ?: ConversionNotifier(this).also { it.ensureChannel(); notifier = it }).buildProgressNotification(
            percent = percent,
            title = title,
            text = notifText(percent),
            paused = paused,
            contentIntent = contentIntent(),
            pauseIntent = actionIntent(ACTION_PAUSE),
            resumeIntent = actionIntent(ACTION_RESUME),
            cancelIntent = actionIntent(ACTION_CANCEL),
        )
    }

    @Suppress("InlinedApi") // константа mediaProcessing (API 35+) вшита как int; manifest/тип FGS согласован, minSdk 34
    private fun startForegroundWith(percent: Int) {
        val notification = buildNotification(percent)
        startForeground(NOTIF_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING)
    }

    private fun updateNotification(force: Boolean = false) {
        if (!running) return
        val n = notifier ?: return
        if (!n.shouldEmit(SystemClock.elapsedRealtime(), force)) return
        n.notifyProgress(buildNotification(lastPercent))
    }

    private fun handleProgressEvent(event: JSONObject) {
        val jobId = currentJobId ?: return
        if (event.optString("job_id") != jobId) return
        val plan = currentPlan ?: return
        if (event.has("item_id") && !event.isNull("item_id")) {
            val rawId = event.optString("item_id", "")
            val entryId = plan.entries.firstOrNull { it.id.toString() == rawId }?.id ?: rawId.toLongOrNull()
            if (entryId != null) {
                val stateRaw = event.optString("state", "")
                val mapped = when (stateRaw) {
                    "converting", "analyzing", "verifying", "publishing" -> "running"
                    "paused" -> "paused"
                    "succeeded", "failed", "cancelled", "interrupted" -> stateRaw
                    "pending" -> "pending"
                    else -> null
                }
                if (mapped != null) itemStates[entryId] = mapped
                val progress = event.optDouble("progress", Double.NaN)
                if (!progress.isNaN()) {
                    itemPercent[entryId] = if (mapped == "succeeded") 100 else (progress * 100.0).toInt().coerceIn(0, 99)
                }
                aggregator.update(entryId, mapped, progress.takeIf { !it.isNaN() })
                if (mapped == "failed" || mapped == "cancelled") {
                    val message = event.optString("message", "")
                    if (message.isNotEmpty()) itemErrors[entryId] = message
                }
            }
        }
        val overall = event.optDouble("overall_percent", Double.NaN)
        val aggregated = aggregator.overall(finalized = aggregator.allTerminal())
        lastPercent = if (!overall.isNaN()) minOf(overall.toInt().coerceIn(0, 100), aggregated.coerceIn(0, 100)) else aggregated
        if (event.has("active_workers")) activeWorkers = event.optInt("active_workers", activeWorkers)
        else activeWorkers = aggregator.activeWorkers()
        val flow = event.optJSONObject("flow_decision")
        if (flow != null && hasPhotos()) {
            workersShown = flow.optInt("workers", workersShown).coerceAtLeast(1)
            val reason = flow.optString("reason", "")
            if (reason.isNotEmpty()) lastLimitReason = reason
        }
        val pauseReason = event.optString("pause_reason", "")
        if (pauseReason == "user") {
            userPaused = true
            observedPauseReasons.add("user")
        }
        if (pauseReason == "thermal") {
            thermalHold = true
            observedPauseReasons.add("thermal")
        }
        if (event.optBoolean("resumed", false) && event.optString("job_state", "") == "running") {
            userPaused = false
            thermalHold = false
        }
        val counts = event.optJSONObject("counts")
        if (counts != null) {
            succeededCounter.set(counts.optInt("succeeded", succeededCounter.get()))
            failedCounter.set(counts.optInt("failed", failedCounter.get()))
            cancelledCounter.set(counts.optInt("cancelled", cancelledCounter.get()))
            completedCounter.set(succeededCounter.get() + failedCounter.get() + cancelledCounter.get() + counts.optInt("interrupted", 0))
        }
        publishState()
        updateNotification()
    }

    private fun updateCountersFromStates(plan: ConversionPlan) {
        var succeeded = 0
        var failed = 0
        var cancelled = 0
        var completed = 0
        for (entry in plan.entries) {
            when (itemStates[entry.id] ?: "pending") {
                "succeeded" -> { succeeded++; completed++ }
                "failed" -> { failed++; completed++ }
                "cancelled" -> { cancelled++; completed++ }
                "interrupted" -> completed++
            }
        }
        succeededCounter.set(succeeded)
        failedCounter.set(failed)
        cancelledCounter.set(cancelled)
        completedCounter.set(completed)
    }

    private fun applyManifest(payload: JSONObject, manifest: JSONObject, plan: ConversionPlan) {
        userPaused = manifest.optBoolean("user_paused", false)
        thermalHold = manifest.optBoolean("thermal_hold", false)
        if (userPaused) observedPauseReasons.add("user")
        if (thermalHold) observedPauseReasons.add("thermal")
        val items = manifest.optJSONArray("items") ?: return
        for (i in 0 until items.length()) {
            val item = items.optJSONObject(i) ?: continue
            val mediaId = item.optJSONObject("media")?.optString("id", "") ?: ""
            val entry = plan.entries.firstOrNull { it.id.toString() == mediaId } ?: continue
            val mapped = when (item.optString("state", "pending")) {
                "pending" -> "pending"
                "analyzing", "converting", "verifying", "publishing" -> "running"
                "paused", "succeeded", "failed", "cancelled", "interrupted" -> item.optString("state")
                else -> item.optString("state", "pending")
            }
            itemStates[entry.id] = mapped
            aggregator.update(entry.id, mapped, if (mapped == "succeeded") 1.0 else null)
            val error = item.optJSONObject("error")
            if (error != null) {
                itemErrors[entry.id] = error.optString("message", AppText.str(R.string.l10n_0010))
            } else if (mapped == "succeeded") {
                itemErrors.remove(entry.id)
            }
            if (mapped == "succeeded") itemPercent[entry.id] = 100
        }
        val flow = payload.optJSONObject("flow_decision")
        if (flow != null && hasPhotos()) {
            workersShown = flow.optInt("workers", workersShown).coerceAtLeast(1)
            val reason = flow.optString("reason", "")
            if (reason.isNotEmpty()) lastLimitReason = reason
        }
        updateCountersFromStates(plan)
        if (!aggregator.allTerminal()) lastPercent = aggregator.overall(false)
    }

    private fun publishState() {
        val plan = currentPlan ?: return
        val pct = lastPercent.coerceIn(0, 100)
        val items = plan.entries.map { entry ->
            val state = itemStates[entry.id] ?: "pending"
            ItemSnapshot(
                entry = entry,
                state = state,
                percent = if (state == "succeeded") 100 else (itemPercent[entry.id] ?: 0).coerceIn(0, 99),
                error = itemErrors[entry.id],
                outputUri = outputUris[entry.id],
                outputBytes = outputSizes[entry.id] ?: 0L,
            )
        }
        val message = when {
            !running && finalMessage != null -> finalMessage!!
            jobCancelled -> AppText.str(R.string.l10n_0011)
            thermalHold -> AppText.str(R.string.l10n_0012, tempTenths?.let { ": $it °C" } ?: "")
            userPaused -> AppText.str(R.string.l10n_0013)
            running -> lastLimitReason.ifEmpty { AppText.str(R.string.l10n_0014) }
            else -> if (failedCounter.get() == 0) AppText.str(R.string.l10n_0015) else AppText.str(R.string.l10n_0016)
        }
        val before = plan.entries.sumOf { it.sizeBytes }
        ConversionState.set { s ->
            s.copy(
                running = running,
                overallPercent = pct,
                activeWorkers = activeWorkers,
                userPaused = userPaused,
                thermalHold = thermalHold,
                tempTenths = tempTenths,
                tempNote = tempNote,
                stopC = plan.settings.thermal.stopC,
                resumeC = resumeThresholdC,
                workers = workersShown,
                limitReason = lastLimitReason,
                message = message,
                items = items,
                savedBytes = savedBytes,
                beforeBytes = before,
                succeeded = succeededCounter.get(),
                failed = failedCounter.get(),
                cancelled = cancelledCounter.get(),
                queuedJobs = runCatching { queueRepo.size() }.getOrDefault(0),
            )
        }
        updateNotification()
    }

    private class JobSetupException(message: String) : Exception(message)

    private fun historyItemFor(entry: MediaEntry): HistoryItem {
        val state = itemStates[entry.id] ?: "pending"
        return HistoryItem(
            id = entry.id,
            name = entry.name,
            kind = if (entry.kind == MediaKind.VIDEO) "video" else "photo",
            uri = entry.uri.toString(),
            folder = entry.folder,
            bucket = entry.bucket,
            dateMs = entry.dateMs,
            sizeBytes = entry.sizeBytes,
            width = entry.width,
            height = entry.height,
            durationMs = entry.durationMs,
            mime = entry.mime,
            format = entry.format,
            state = state,
            error = itemErrors[entry.id],
            outputUri = outputUris[entry.id],
            outputBytes = outputSizes[entry.id] ?: 0L,
        )
    }

    private fun pauseReasonString(): String? =
        observedPauseReasons.toSet().sorted().joinToString(",").takeIf { it.isNotEmpty() }

    private fun finalHistoryStatus(): String {
        val ok = succeededCounter.get()
        val failed = failedCounter.get()
        return when {
            jobCancelled -> "cancelled"
            failed > 0 && ok > 0 -> "partially_completed"
            failed > 0 -> "failed"
            ok > 0 -> "completed"
            finalMessage != null -> "failed"
            else -> "completed"
        }
    }

    private fun runJob(plan: ConversionPlan) {
        val jobId = "android-${System.currentTimeMillis()}-${System.nanoTime() % 100000}"
        currentJobId = jobId
        val jobRoot = File(cacheDir, "jobs/$jobId")
        val outRoot = File(jobRoot, "out")
        try {
            executeJob(plan, jobId, jobRoot, outRoot)
        } catch (e: JobSetupException) {
            if (!timedOut) {
                finalMessage = e.message ?: AppText.str(R.string.l10n_0017)
                markUnfinishedFailed(plan, finalMessage!!)
            }
        } catch (e: Throwable) {
            if (!timedOut) {
                finalMessage = AppText.str(R.string.l10n_0018, e.message ?: e.javaClass.simpleName)
                markUnfinishedFailed(plan, finalMessage!!)
            }
        } finally {
            thermalMonitor?.stop()
            thermalMonitor = null
            val started = historyStarted
            if (started != null) {
                val finalItems = plan.entries.map {
                    if (timedOut && (itemStates[it.id] ?: "pending") !in TERMINAL_STATES) {
                        historyItemFor(it).copy(state = "cancelled", error = FGS_TIMEOUT_MESSAGE)
                    } else {
                        historyItemFor(it)
                    }
                }
                runCatching {
                    if (timedOut) {
                        if (historyTimedOutJobId != started.jobId) {
                            historyRepo.recordFinish(
                                started = started,
                                status = "cancelled",
                                items = finalItems,
                                savedBytes = savedBytes,
                                pauseReason = PAUSE_REASON_FGS_TIMEOUT,
                                message = FGS_TIMEOUT_MESSAGE,
                            )
                        }
                    } else {
                        historyRepo.recordFinish(
                            started = started,
                            status = finalHistoryStatus(),
                            items = finalItems,
                            savedBytes = savedBytes,
                            pauseReason = pauseReasonString() ?: if (started.status == "running" && jobCancelled) "user" else null,
                            message = finalMessage,
                        )
                    }
                }
            }
            CoreBridge.clearProgressListener()
            currentJobId?.let { runCatching { CoreBridge.cancelJob(it) } }
            jobRoot.deleteRecursively()
            finishJob()
            if (timedOut && ::historyDb.isInitialized) runCatching { historyDb.close() }
        }
    }

    private fun markUnfinishedFailed(plan: ConversionPlan, message: String) {
        for (entry in plan.entries) {
            val state = itemStates[entry.id] ?: "pending"
            if (state != "succeeded" && state != "failed" && state != "cancelled") {
                itemStates[entry.id] = "failed"
                itemErrors[entry.id] = message
            }
        }
        updateCountersFromStates(plan)
        aggregator.reset(plan.entries.map { it.id })
        for (entry in plan.entries) {
            aggregator.update(entry.id, itemStates[entry.id], 1.0)
        }
        lastPercent = 100
    }

    private fun executeJob(plan: ConversionPlan, jobId: String, jobRoot: File, outRoot: File) {
        val pendingHistory = plan.entries.map { historyItemFor(it) }
        historyStarted = historyRepo.recordStart(
            jobId = jobId,
            items = pendingHistory,
            photoCodec = plan.photo.codec.ext,
            videoContainer = plan.video.container.ext,
            predictedLowBytes = null,
            predictedExpectedBytes = null,
            predictedHighBytes = null,
        )
        if (timedOut) throw JobSetupException(FGS_TIMEOUT_MESSAGE)
        if (plan.settings.chargingOnly && !isCharging()) {
            throw JobSetupException(AppText.str(R.string.l10n_0019))
        }
        val inDir = File(jobRoot, "in").apply { mkdirs() }
        outRoot.mkdirs()
        OutputDestination.validate(this, plan.settings)?.let { throw JobSetupException(it) }
        val photos = plan.entries.filter { it.kind == MediaKind.PHOTO }
        val videos = plan.entries.filter { it.kind == MediaKind.VIDEO }
        val estimate = CoreBridge.estimateSelection(photos, videos, plan.photo, plan.video, plan.featurePolicies)
        if (estimate.error != null) throw JobSetupException(AppText.str(R.string.l10n_0020, estimate.error))
        historyStarted = historyRepo.updatePrediction(historyStarted!!, estimate.low, estimate.expected, estimate.high)
        OutputLayoutPlanner.preflight(this, plan.settings, estimate.high)?.let { throw JobSetupException(it) }
        val layout = OutputLayoutPlanner.plan(this, plan.entries, plan.photo, plan.video, plan.settings)
        if (layout.error != null) throw JobSetupException(AppText.str(R.string.l10n_0021, layout.error))
        if (layout.entries.size != plan.entries.size) throw JobSetupException(AppText.str(R.string.l10n_0022))
        val inputs = mutableMapOf<Long, File>()
        for (entry in plan.entries) {
            inputs[entry.id] = try {
                Engine.inputFor(this, entry, inDir)
            } catch (e: Exception) {
                throw JobSetupException(AppText.str(R.string.l10n_0023, entry.name, e.message))
            }
        }
        val cores = Runtime.getRuntime().availableProcessors()
        val am = getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val mem = ActivityManager.MemoryInfo()
        am.getMemoryInfo(mem)
        val monitor = ThermalMonitor(this, AndroidBatteryTemperatureSource(this), onReading = { reading ->
            when (reading) {
                is TemperatureReading.Available -> {
                    tempTenths = reading.tenths / 10
                    tempNote = null
                }
                is TemperatureReading.Unavailable -> tempNote = AppText.str(R.string.l10n_0024, reading.reason)
            }
        })
        thermalMonitor = monitor
        monitor.start()
        val initialReading = monitor.latest
        val temp = (initialReading as? TemperatureReading.Available)?.tenths
        tempTenths = temp?.let { it / 10 }
        if (initialReading is TemperatureReading.Unavailable) tempNote = AppText.str(R.string.l10n_0025, initialReading.reason)
        val maxPixels = photos.maxOfOrNull { it.width.toLong() * it.height.toLong() } ?: 0L
        if (!CoreBridge.setProgressListener(progressListener)) {
            throw JobSetupException(AppText.str(R.string.l10n_0026))
        }
        if (photos.isEmpty()) {
            val threads = CoreBridge.powerThreads(plan.settings.powerMode, cores)
            workersShown = 1
            lastLimitReason = AppText.str(R.string.l10n_0027, threads)
        }
        val started = CoreBridge.startConversionJob(
            jobId, plan.entries, inputs, layout.entries, outRoot,
            Engine.ffmpeg(this).absolutePath, plan, cores, mem.availMem, temp, maxPixels,
        )
        if (started.error != null) throw JobSetupException(AppText.str(R.string.l10n_0028, started.error))
        currentJobId = started.jobId
        if (photos.isNotEmpty()) workersShown = maxOf(1, started.flowWorkers)
        else workersShown = 1

        var terminalState: String? = null
        while (true) {
            val reading = thermalMonitor?.latest ?: TemperatureReading.Unavailable(AppText.str(R.string.l10n_0029))
            when (reading) {
                is TemperatureReading.Available -> {
                    tempTenths = reading.tenths / 10
                    tempNote = null
                }
                is TemperatureReading.Unavailable -> {
                    tempTenths = null
                    tempNote = AppText.str(R.string.l10n_0024, reading.reason)
                }
            }
            if (plan.settings.thermal.enabled) {
                val thermalEvent = thermalController.evaluate(reading, plan.settings.thermal)
                if (thermalEvent != null && thermalEvent.error == null) {
                    if (thermalEvent.resumeCelsius > 0) resumeThresholdC = thermalEvent.resumeCelsius
                    if (thermalHold != thermalEvent.paused) thermalHold = thermalEvent.paused
                    if (thermalHold) observedPauseReasons.add("thermal")
                    tempNote = thermalController.lastNote
                } else if (thermalEvent != null) {
                    tempNote = thermalEvent.error
                } else {
                    tempNote = thermalController.lastNote ?: tempNote
                }
            } else {
                thermalHold = false
                thermalController.evaluate(reading, plan.settings.thermal)
                tempNote = null
            }
            val snapshot = CoreBridge.jobSnapshot(currentJobId ?: jobId)
            if (snapshot.ok && snapshot.payload != null) {
                val manifest = snapshot.payload.optJSONObject("manifest")
                if (manifest != null) {
                    applyManifest(snapshot.payload, manifest, plan)
                    val state = manifest.optString("state", "")
                    if (state in setOf("completed", "partially_completed", "cancelled", "failed")) {
                        terminalState = state
                        break
                    }
                }
            } else if (snapshot.error != null && snapshot.error.contains(AppText.str(R.string.l10n_0030))) {
                throw JobSetupException(AppText.str(R.string.l10n_0031, snapshot.error))
            }
            publishState()
            Thread.sleep(120)
        }

        // Публикация подтверждённых результатов в выбранное назначение (MediaStore или SAF).
        val layoutByMedia = layout.entries.associateBy { it.mediaId }
        var publishedFailures = 0
        val safTree = if (OutputDestination.mode(plan.settings) == OutputDestination.Mode.SAF) {
            OutputDestination.safTreeUri(plan.settings)
        } else {
            null
        }
        for (entry in plan.entries) {
            if ((itemStates[entry.id] ?: "") != "succeeded") continue
            val row = layoutByMedia[entry.id.toString()]
            val file = row?.let { File(outRoot, it.relativePath) }
            if (row == null || file == null || !file.isFile) {
                itemStates[entry.id] = "failed"
                itemErrors[entry.id] = AppText.str(R.string.l10n_0032)
                publishedFailures++
                continue
            }
            val uri = if (safTree != null) {
                val mime = if (entry.kind == MediaKind.PHOTO) plan.photo.codec.mime else plan.video.container.mime
                SafSink.publish(this, safTree, file, row, mime)
            } else {
                MediaStoreSink.publish(this, file, entry, row, plan.photo, plan.video)
            }
            if (uri == null) {
                itemStates[entry.id] = "failed"
                itemErrors[entry.id] = AppText.str(R.string.l10n_0033) +
                    if (safTree != null) AppText.str(R.string.l10n_0034) else AppText.str(R.string.l10n_0035)
                publishedFailures++
            } else {
                outputUris[entry.id] = uri.toString()
                outputSizes[entry.id] = file.length()
            }
        }
        updateCountersFromStates(plan)
        aggregator.reset(plan.entries.map { it.id })
        plan.entries.forEach { entry ->
            aggregator.update(entry.id, itemStates[entry.id], 1.0)
        }
        savedBytes = plan.entries.sumOf { entry ->
            if (itemStates[entry.id] == "succeeded") {
                val outBytes = outputSizes[entry.id] ?: 0L
                (entry.sizeBytes - outBytes).coerceAtLeast(0)
            } else 0L
        }
        val ok = succeededCounter.get()
        val failed = failedCounter.get()
        val stateFinal = if (jobCancelled) "cancelled" else terminalState
        lastPercent = if (stateFinal == "cancelled") lastPercent.coerceIn(0, 99) else 100
        if (!timedOut) {
            finalMessage = when {
                stateFinal == "cancelled" || jobCancelled -> AppText.str(R.string.l10n_0036, ok, failed)
                failed > 0 || publishedFailures > 0 -> AppText.str(R.string.l10n_0037, ok, failed)
                else -> AppText.str(R.string.l10n_0038, ok, formatBytes(savedBytes.coerceAtLeast(0)))
            }
        }
        if (stateFinal == "cancelled") Thread.sleep(250)
        activeWorkers = 0
    }

    private fun finishJob() {
        running = false
        activeWorkers = 0
        thermalMonitor?.stop()
        thermalMonitor = null
        releaseWakeLock()
        currentPlan?.let { updateCountersFromStates(it) }
        publishState()
        val percent = if (jobCancelled) lastPercent.coerceIn(0, 99) else 100
        lastPercent = percent
        val ok = succeededCounter.get()
        val failed = failedCounter.get()
        val cancelled = cancelledCounter.get()
        val message = finalMessage ?: when {
            timedOut -> FGS_TIMEOUT_MESSAGE
            jobCancelled -> AppText.str(R.string.l10n_0036, ok, failed)
            failed > 0 -> AppText.str(R.string.l10n_0037, ok, failed)
            else -> AppText.str(R.string.l10n_0038, ok, formatBytes(savedBytes.coerceAtLeast(0)))
        }
        val next = if (timedOut) null else queueRepo.poll()
        ConversionState.set { s ->
            s.copy(
                running = false,
                finished = next == null,
                overallPercent = percent,
                activeWorkers = 0,
                message = message,
                succeeded = ok,
                failed = failed,
                cancelled = cancelled,
                savedBytes = savedBytes,
            )
        }
        if (next != null) {
            // Очередь: сервис остаётся foreground и сразу запускает следующее задание;
            // finished=false не даёт UI/тестам принять паузу между заданиями за финал.
            main.post {
                if (!running) launchPlan(next) else queueRepo.enqueue(next)
            }
            publishState()
            return
        }
        try {
            // Сначала снимаем foreground-уведомление прогресса, затем публикуем итоговое.
            stopForeground(STOP_FOREGROUND_REMOVE)
            val n = notifier
            if (n != null) {
                val final = n.buildFinalNotification(
                    percent = percent,
                    title = if (timedOut) AppText.str(R.string.l10n_0039) else if (jobCancelled) AppText.str(R.string.l10n_0040) else AppText.str(R.string.l10n_0041),
                    text = message,
                    contentIntent = contentIntent(),
                )
                n.notifyFinal(final)
            }
        } catch (_: Throwable) {
        }
        publishState()
        stopSelf()
    }

    internal fun seedRunningJobForTimeoutTest(plan: ConversionPlan, jobId: String = "timeout-test-${System.nanoTime()}"): String {
        currentPlan = plan
        totalItems = plan.entries.size
        running = true
        timedOut = false
        jobCancelled = false
        historyTimedOutJobId = null
        currentJobId = jobId
        itemStates.clear()
        itemPercent.clear()
        itemErrors.clear()
        aggregator.reset(plan.entries.map { it.id })
        val items = plan.entries.map { historyItemFor(it) }
        val started = historyRepo.recordStart(
            jobId = jobId,
            items = items,
            photoCodec = plan.photo.codec.ext,
            videoContainer = plan.video.container.ext,
            predictedLowBytes = null,
            predictedExpectedBytes = null,
            predictedHighBytes = null,
        )
        historyStarted = started
        return jobId
    }

    internal fun historyRecordForTest(jobId: String): HistoryRecord? = runCatching { historyRepo.find(jobId) }.getOrNull()

    @Suppress("DEPRECATION")
    override fun onTimeout(startId: Int, fgsType: Int) {
        try {
            val plan = currentPlan
            if (running || plan != null) {
                timedOut = true
                jobCancelled = true
                finalMessage = FGS_TIMEOUT_MESSAGE
                observedPauseReasons.add(PAUSE_REASON_FGS_TIMEOUT)
                currentJobId?.let { runCatching { CoreBridge.cancelJob(it) } }
                runCatching { queueRepo.clear() }
                val started = historyStarted
                if (started != null && historyTimedOutJobId != started.jobId) {
                    val items = plan?.entries?.map { entry ->
                        val state = itemStates[entry.id] ?: "pending"
                        if (state in TERMINAL_STATES) historyItemFor(entry)
                        else historyItemFor(entry).copy(state = "cancelled", error = FGS_TIMEOUT_MESSAGE)
                    } ?: emptyList()
                    runCatching {
                        historyRepo.recordFinish(
                            started = started,
                            status = "cancelled",
                            items = items,
                            savedBytes = savedBytes,
                            pauseReason = PAUSE_REASON_FGS_TIMEOUT,
                            message = FGS_TIMEOUT_MESSAGE,
                        )
                    }
                    historyTimedOutJobId = started.jobId
                }
                runCatching { StagingCleanup.cleanStaging(this) }
                publishState()
            } else {
                runCatching { queueRepo.clear() }
                runCatching { StagingCleanup.cleanStaging(this) }
            }
        } finally {
            stopSelf(startId)
        }
    }

    override fun onDestroy() {
        thermalMonitor?.stop()
        thermalMonitor = null
        releaseWakeLock()
        // Очередь не очищается: pending-планы хранятся в Room и переживают смерть процесса.
        if (running && !timedOut) {
            jobCancelled = true
            observedPauseReasons.add("service_destroyed")
            currentJobId?.let { runCatching { CoreBridge.cancelJob(it) } }
            ConversionState.set { s ->
                s.copy(running = false, finished = true, message = AppText.str(R.string.l10n_0042))
            }
        }
        if (worker?.isAlive != true && ::historyDb.isInitialized) {
            runCatching { historyDb.close() }
        }
        super.onDestroy()
    }
}
