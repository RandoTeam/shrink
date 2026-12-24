package dev.randoteam.shrink

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import java.io.File
import java.util.concurrent.atomic.AtomicLong

/**
 * Инфраструктура Android E2E (шаги 39/40/41/42/49): реальный ConversionService,
 * реальные ассеты-фикстуры, ожидание снимков ConversionState, проверка вывода/истории.
 */
object E2ETestSupport {
    private val inst get() = InstrumentationRegistry.getInstrumentation()
    private val counter = AtomicLong(System.nanoTime())
    private val ownDir: File get() = File(inst.targetContext.cacheDir, "e2e-tests").apply { mkdirs() }

    fun context(): Context = inst.targetContext

    fun asset(name: String): ByteArray =
        inst.context.assets.open("fixtures/$name").use { it.readBytes() }

    data class Input(val file: File, val entry: MediaEntry)

    fun stagingRoot(): File = File(ownDir, "run-${counter.incrementAndGet()}").apply { mkdirs() }

    fun stage(
        assetName: String,
        fileName: String,
        id: Long,
        kind: MediaKind,
        folder: String,
        bucket: String,
        width: Int,
        height: Int,
        durationMs: Long,
        mime: String,
        format: String,
        root: File = stagingRoot(),
    ): Input {
        val file = File(root, fileName)
        file.parentFile.mkdirs()
        file.writeBytes(asset(assetName))
        val entry = MediaEntry(
            id = id,
            uri = Uri.fromFile(file),
            kind = kind,
            name = fileName,
            folder = folder,
            bucket = bucket,
            dateMs = 1_700_000_000_000L + id,
            sizeBytes = file.length(),
            width = width,
            height = height,
            durationMs = durationMs,
            mime = mime,
            format = format,
        )
        return Input(file, entry)
    }

    fun startScenario(): ActivityScenario<MainActivity> {
        val scenario = ActivityScenario.launch(MainActivity::class.java)
        waitUntil(15_000, "MainActivity/StartupRecovery не завершился") { StartupRecovery.completed }
        return scenario
    }

    fun snapshot(): ConversionSnapshot {
        var state: ConversionSnapshot? = null
        inst.runOnMainSync { state = ConversionState.state.value }
        return state ?: ConversionSnapshot()
    }

    fun describe(s: ConversionSnapshot): String =
        "running=${s.running} finished=${s.finished} pct=${s.overallPercent} msg=${s.message} " +
            "ok=${s.succeeded} failed=${s.failed} cancelled=${s.cancelled} saved=${s.savedBytes} " +
            "workers=${s.workers}/${s.activeWorkers} limit=${s.limitReason} " +
            "items=${s.items.map { "${it.entry.name}:${it.state}:${it.percent}:${it.error}" }}"

    fun waitUntil(timeoutMs: Long, message: String, predicate: () -> Boolean) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            if (predicate()) return
            Thread.sleep(40)
        }
        throw AssertionError("$message; snapshot=${describe(snapshot())}")
    }

    fun startPlan(context: Context, plan: ConversionPlan) {
        ConversionState.plan = plan
        ConversionState.reset(plan)
        val intent = Intent(context, ConversionService::class.java).setAction(ConversionService.ACTION_START)
        context.startForegroundService(intent)
        waitUntil(8_000, "сервис не начал задание") {
            val s = snapshot()
            s.running || s.finished
        }
    }

    fun waitFinished(context: Context, timeoutMs: Long = 150_000): ConversionSnapshot {
        waitUntil(timeoutMs, "задание не завершилось за ${timeoutMs}ms") {
            val s = snapshot()
            s.finished && !s.running
        }
        val final = snapshot()
        // Даём onDestroy сервиса и Room-записи завершиться.
        Thread.sleep(300)
        return final
    }

    fun action(context: Context, action: String) {
        val intent = Intent(context, ConversionService::class.java).setAction(action)
        try {
            context.startService(intent)
        } catch (_: IllegalStateException) {
            context.startForegroundService(intent)
        }
    }

    fun copyUriToFile(context: Context, uri: String, target: File): File {
        target.parentFile?.mkdirs()
        context.contentResolver.openInputStream(Uri.parse(uri))?.use { input ->
            target.outputStream().use { output -> input.copyTo(output) }
        } ?: throw AssertionError("Не удалось прочитать результат $uri")
        return target
    }

    fun deleteOutput(context: Context, uri: String?) {
        if (uri.isNullOrBlank()) return
        runCatching { context.contentResolver.delete(Uri.parse(uri), null, null) }
    }

    fun cleanup(inputs: List<Input>, outputs: List<String?>, scenario: ActivityScenario<MainActivity>?) {
        val ctx = context()
        outputs.forEach { deleteOutput(ctx, it) }
        inputs.map { it.file.parentFile }.distinct().forEach { runCatching { it?.deleteRecursively() } }
        runCatching { scenario?.close() }
        Thread.sleep(250)
    }

    fun probePhoto(output: File): JSONObject {
        val request = JSONObject()
            .put("media_id", "e2e-photo")
            .put("kind", "photo")
            .put("path", output.absolutePath)
            .put("format_hint", output.extension.lowercase())
        return JSONObject(dev.randoteam.shrink.core.probeFeatures(request.toString()))
    }

    fun probeVideo(output: File): JSONObject {
        val ctx = context()
        val request = JSONObject()
            .put("media_id", "e2e-video")
            .put("kind", "video")
            .put("path", output.absolutePath)
            .put("format_hint", output.extension.lowercase())
            .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
        return JSONObject(dev.randoteam.shrink.core.probeFeatures(request.toString()))
    }

    fun grantNotifications(context: Context) {
        try {
            val pfd = inst.uiAutomation.executeShellCommand(
                "pm grant ${context.packageName} android.permission.POST_NOTIFICATIONS",
            )
            android.os.ParcelFileDescriptor.AutoCloseInputStream(pfd).use { it.readBytes() }
        } catch (_: Exception) {
        }
        Thread.sleep(150)
    }

    fun mediaStoreRelativePath(context: Context, uri: String): String? {
        return try {
            context.contentResolver.query(Uri.parse(uri), arrayOf(android.provider.MediaStore.MediaColumns.RELATIVE_PATH), null, null, null)
                ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        } catch (_: Exception) {
            null
        }
    }

    fun mediaStoreDisplayName(context: Context, uri: String): String? {
        return try {
            context.contentResolver.query(Uri.parse(uri), arrayOf(android.provider.MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor -> if (cursor.moveToFirst()) cursor.getString(0) else null }
        } catch (_: Exception) {
            null
        }
    }

    /** Дочерние процессы приложения (ffmpeg) из /proc: pid, состояние (R/S/T), имя. */
    data class ChildProcess(val pid: Int, val state: Char, val name: String)

    fun childProcesses(): List<ChildProcess> {
        val myPid = android.os.Process.myPid()
        val result = mutableListOf<ChildProcess>()
        val proc = File("/proc")
        val dirs = proc.listFiles()?.filter { it.isDirectory && it.name.all(Char::isDigit) } ?: return result
        val regex = Regex("""^(\d+) \((.*)\) (\S) (\d+)""")
        for (dir in dirs) {
            val stat = try {
                File(dir, "stat").readText()
            } catch (_: Exception) {
                continue
            }
            val m = regex.find(stat) ?: continue
            val pid = m.groupValues[1].toIntOrNull() ?: continue
            val comm = m.groupValues[2]
            val state = m.groupValues[3].firstOrNull() ?: '?'
            val ppid = m.groupValues[4].toIntOrNull() ?: continue
            if (ppid == myPid && (comm.contains("ffmpeg") || comm.contains("shrink"))) {
                result += ChildProcess(pid, state, comm)
            }
        }
        return result
    }

    fun recordHistory(context: Context, matcher: (dev.randoteam.shrink.data.jobs.HistoryRecord) -> Boolean): dev.randoteam.shrink.data.jobs.HistoryRecord? {
        val db = dev.randoteam.shrink.data.db.ShrinkDatabase.build(context)
        return try {
            val repo = dev.randoteam.shrink.data.jobs.JobHistoryRepository(db.jobHistoryDao())
            repo.list().firstOrNull(matcher)
        } finally {
            runCatching { db.close() }
        }
    }

    fun tinyVideoConfig() = VideoConfig(
        encoder = VideoEncoder.SVT_AV1,
        container = VideoContainer.MP4,
        crf = 45,
        preset = 10,
        tenBit = true,
        filmGrain = 8,
        denoise = 0,
        sharpen = 0,
        deband = true,
        audio = AudioCodec.COPY,
    )

    fun longVideoConfig() = VideoConfig(
        encoder = VideoEncoder.SVT_AV1,
        container = VideoContainer.MP4,
        crf = 40,
        preset = 4,
        tenBit = false,
        filmGrain = 0,
        denoise = 0,
        sharpen = 0,
        deband = false,
        audio = AudioCodec.COPY,
    )
}
