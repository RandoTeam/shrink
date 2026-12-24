package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.Locale

/** E2E паузы/возобновления/отмены видео (шаги 41/49): реальный SIGSTOP/SIGCONT и staging. */
@RunWith(AndroidJUnit4::class)
class PauseResumeE2ETest {
    private val ctx = E2ETestSupport.context()

    private fun stagingFiles(): List<File> =
        File(ctx.cacheDir, "jobs").walkTopDown().filter { it.isFile && it.name.contains(".shrink-part") }.toList()

    @Test
    fun pauseFreezesChildProcessAndResumeFinishesSameJob() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("long-video.mp4", "e2e-$stamp-long.mp4", 860000L + (stamp % 10000), MediaKind.VIDEO, "Movies/E2E", "E2E", 160, 120, 6000, "video/mp4", "mp4")
        val outputs = mutableListOf<String?>()
        val cfg = E2ETestSupport.longVideoConfig()
        val plan = ConversionPlan(
            entries = listOf(input.entry), photo = PhotoConfig(), video = cfg,
            settings = AppSettings(powerMode = 1, smartPhoto = false, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        var verify: File? = null
        try {
            E2ETestSupport.startPlan(ctx, plan)
            // Ждём, пока активный FFmpeg-процесс появится и задание реально начнёт конвертацию.
            E2ETestSupport.waitUntil(30_000, "FFmpeg-процесс не появился") {
                E2ETestSupport.childProcesses().isNotEmpty() && E2ETestSupport.snapshot().running
            }
            val childBefore = E2ETestSupport.childProcesses()
            assertTrue("дочерний ffmpeg не найден", childBefore.isNotEmpty())

            E2ETestSupport.action(ctx, ConversionService.ACTION_PAUSE)
            E2ETestSupport.waitUntil(10_000, "пауза не применилась") {
                val s = E2ETestSupport.snapshot()
                s.userPaused && (E2ETestSupport.childProcesses().any { it.state == 'T' } || s.items.any { it.state == "paused" })
            }
            val pausedSnapshot = E2ETestSupport.snapshot()
            assertTrue(pausedSnapshot.userPaused)
            assertTrue("overallPercent=${pausedSnapshot.overallPercent}", pausedSnapshot.overallPercent <= 100)
            val stoppedChildren = E2ETestSupport.childProcesses().filter { it.state == 'T' }
            assertTrue("ожидался остановленный SIGSTOP процесс: ${E2ETestSupport.childProcesses()}", stoppedChildren.isNotEmpty())
            val stoppedPid = stoppedChildren.first().pid

            val stagingBefore = stagingFiles().associate { it.absolutePath to it.length() }
            val pctBefore = E2ETestSupport.snapshot().overallPercent
            Thread.sleep(1500)
            val pctAfter = E2ETestSupport.snapshot().overallPercent
            assertEquals("процент не должен расти на паузе", pctBefore, pctAfter)
            val stagingAfter = stagingFiles().associate { it.absolutePath to it.length() }
            for ((path, size) in stagingAfter) {
                val old = stagingBefore[path]
                if (old != null) {
                    assertEquals("staging $path вырос на паузе", old, size)
                }
            }
            val stillStopped = E2ETestSupport.childProcesses().firstOrNull { it.pid == stoppedPid }
            assertTrue("тот же PID должен оставаться замороженным: $stillStopped", stillStopped == null || stillStopped.state == 'T')

            E2ETestSupport.action(ctx, ConversionService.ACTION_RESUME)
            E2ETestSupport.waitUntil(10_000, "возобновление не применилось") {
                val s = E2ETestSupport.snapshot()
                !s.userPaused && (s.running || s.finished)
            }
            // Сразу после SIGCONT тот же PID должен быть жив и не в состоянии T (если успел не завершиться).
            Thread.sleep(150)
            val afterResume = E2ETestSupport.childProcesses().firstOrNull { it.pid == stoppedPid }
            if (afterResume != null) {
                assertTrue("PID после resume должен продолжить работу: $afterResume", afterResume.state != 'T')
            }

            val final = E2ETestSupport.waitFinished(ctx, 150_000)
            assertEquals("задание должно завершиться успешно: ${E2ETestSupport.describe(final)}", 1, final.succeeded)
            assertEquals(0, final.failed)
            assertEquals(100, final.overallPercent)
            val uri = final.items.single().outputUri
            assertNotNull(uri)
            outputs += uri
            verify = E2ETestSupport.copyUriToFile(ctx, uri!!, File(E2ETestSupport.stagingRoot(), "paused-verify.mp4"))
            val probe = E2ETestSupport.probeVideo(verify).getJSONObject("probe")
            assertEquals("av1", probe.getString("video_codec"))
            assertTrue(probe.getLong("duration_ms") >= 5000)
            assertTrue("staging должен быть очищен", stagingFiles().isEmpty())
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == input.entry.name } }
            assertNotNull(record)
            assertEquals("completed", record!!.status)
            assertNotNull("причина паузы должна быть в истории", record.pauseReason)
            assertTrue("pauseReason=${record.pauseReason}", record.pauseReason!!.contains("user"))
        } finally {
            verify?.parentFile?.deleteRecursively()
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }

    @Test
    fun cancelStopsVideoAndRemovesStaging() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("long-video.mp4", "e2e-$stamp-cancel.mp4", 861000L + (stamp % 10000), MediaKind.VIDEO, "Movies/E2E", "E2E", 160, 120, 6000, "video/mp4", "mp4")
        val outputs = mutableListOf<String?>()
        val plan = ConversionPlan(
            entries = listOf(input.entry), photo = PhotoConfig(), video = E2ETestSupport.longVideoConfig(),
            settings = AppSettings(powerMode = 1, smartPhoto = false, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        try {
            E2ETestSupport.startPlan(ctx, plan)
            E2ETestSupport.waitUntil(30_000, "FFmpeg не запустился для отмены") {
                E2ETestSupport.childProcesses().isNotEmpty() && E2ETestSupport.snapshot().running
            }
            E2ETestSupport.action(ctx, ConversionService.ACTION_CANCEL)
            val final = E2ETestSupport.waitFinished(ctx, 60_000)
            assertEquals("отменённое задание: ${E2ETestSupport.describe(final)}", 0, final.succeeded)
            assertTrue("cancel должен дать cancelled или failed", final.cancelled + final.failed >= 1)
            assertTrue("не должно быть outputUri у отменённого", final.items.all { it.outputUri == null })
            outputs += final.items.map { it.outputUri }
            E2ETestSupport.waitUntil(10_000, "staging не очищен после отмены") { stagingFiles().isEmpty() && E2ETestSupport.childProcesses().isEmpty() }
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == input.entry.name } }
            assertNotNull(record)
            assertEquals("cancelled", record!!.status)
            assertEquals(0, record.succeeded)
        } finally {
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }
}
