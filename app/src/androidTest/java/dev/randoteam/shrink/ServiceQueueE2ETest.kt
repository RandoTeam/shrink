package dev.randoteam.shrink

import android.content.Intent
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.JobQueueRepository
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E персистентной очереди заданий (G5.4): второй ACTION_START во время первого и восстановление из Room. */
@RunWith(AndroidJUnit4::class)
class ServiceQueueE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun secondStartDuringFirstJobRunsAfterFirstAndRecordsBothHistories() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val first = E2ETestSupport.stage(
            "long-video.mp4", "queue-$stamp-first.mp4", 930000L + (stamp % 1000),
            MediaKind.VIDEO, "Movies/Queue", "Queue", 160, 120, 6000, "video/mp4", "mp4", root,
        )
        val second = E2ETestSupport.stage(
            "photo64.png", "queue-$stamp-second.png", 930500L + (stamp % 1000),
            MediaKind.PHOTO, "Pictures/Queue", "Queue", 64, 48, 0, "image/png", "png", root,
        )
        val outputs = mutableListOf<String?>()
        val firstPlan = ConversionPlan(
            entries = listOf(first.entry),
            photo = PhotoConfig(),
            video = E2ETestSupport.longVideoConfig(),
            settings = AppSettings(powerMode = 1, smartPhoto = false, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        val secondPlan = ConversionPlan(
            entries = listOf(second.entry),
            photo = PhotoConfig(codec = PhotoCodec.WEBP, quality = 75, effort = 3),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        try {
            E2ETestSupport.startPlan(ctx, firstPlan)
            E2ETestSupport.waitUntil(30_000, "первое задание не запустило FFmpeg") {
                E2ETestSupport.childProcesses().isNotEmpty() && E2ETestSupport.snapshot().running
            }
            // Пока первое задание выполняется, отправляем второй ACTION_START.
            ConversionState.plan = secondPlan
            val intent = Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_START)
            ctx.startForegroundService(intent)
            E2ETestSupport.waitUntil(10_000, "второй план не попал в персистентную очередь") {
                E2ETestSupport.snapshot().queuedJobs == 1
            }
            // Первое задание завершается, сервис автоматически запускает второе.
            E2ETestSupport.waitUntil(180_000, "очередное (второе) задание не завершилось") {
                val s = E2ETestSupport.snapshot()
                s.finished && !s.running && s.queuedJobs == 0 &&
                    s.succeeded == 1 && s.failed == 0 &&
                    s.items.size == 1 && s.items.single().entry.id == second.entry.id &&
                    s.items.single().state == "succeeded"
            }
            val finalSecond = E2ETestSupport.waitFinished(ctx, 20_000)
            assertEquals(E2ETestSupport.describe(finalSecond), 1, finalSecond.succeeded)
            assertEquals(0, finalSecond.queuedJobs)
            outputs += finalSecond.items.map { it.outputUri }

            // История должна содержать обе записи; первая завершена до запуска второй.
            E2ETestSupport.waitUntil(10_000, "в истории нет обеих записей") {
                val firstRecord = E2ETestSupport.recordHistory(ctx) { r ->
                    r.items.any { it.name == first.entry.name }
                }
                val secondRecord = E2ETestSupport.recordHistory(ctx) { r ->
                    r.items.any { it.name == second.entry.name }
                }
                firstRecord?.status == "completed" && secondRecord?.status == "completed"
            }
            val firstRecord = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == first.entry.name } }
            val secondRecord = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == second.entry.name } }
            assertNotNull(firstRecord)
            assertNotNull(secondRecord)
            assertEquals(1, firstRecord!!.succeeded)
            assertEquals(1, secondRecord!!.succeeded)
            assertTrue("второе задание должно завершиться позже первого",
                secondRecord.createdAtMs >= firstRecord.createdAtMs)
            outputs += firstRecord.items.map { it.outputUri }
            outputs += secondRecord.items.map { it.outputUri }
        } finally {
            E2ETestSupport.cleanup(listOf(first, second), outputs, scenario)
        }
    }

    @Test
    fun queuedPlanInRoomIsRestoredAndRunOnNextServiceStart() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val photo = E2ETestSupport.stage(
            "photo64.png", "restore-$stamp.png", 931000L + (stamp % 1000),
            MediaKind.PHOTO, "Pictures/Restore", "Restore", 64, 48, 0, "image/png", "png", root,
        )
        val plan = ConversionPlan(
            entries = listOf(photo.entry),
            photo = PhotoConfig(codec = PhotoCodec.WEBP, quality = 75, effort = 3),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        val outputs = mutableListOf<String?>()
        try {
            // Имитируем состояние после смерти процесса: план есть только в Room, ConversionState.plan=null.
            val db = ShrinkDatabase.build(ctx)
            try {
                val queue = JobQueueRepository(db.jobQueueDao())
                queue.clear()
                queue.enqueue(plan)
                assertEquals(1, queue.size())
            } finally {
                db.close()
            }
            ConversionState.plan = null
            val intent = Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_START)
            ctx.startForegroundService(intent)
            E2ETestSupport.waitUntil(120_000, "восстановленный из Room план не завершился") {
                val s = E2ETestSupport.snapshot()
                s.finished && !s.running && s.succeeded == 1 && s.failed == 0 &&
                    s.items.size == 1 && s.items.single().entry.id == photo.entry.id &&
                    s.items.single().state == "succeeded"
            }
            val final = E2ETestSupport.waitFinished(ctx, 20_000)
            assertEquals(E2ETestSupport.describe(final), 1, final.succeeded)
            assertEquals(0, final.queuedJobs)
            val uri = final.items.single().outputUri
            assertNotNull(uri)
            outputs += uri
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == photo.entry.name } }
            assertNotNull("восстановленное задание не попало в историю", record)
            assertEquals("completed", record!!.status)
            assertEquals(1, record.succeeded)
            val dbAfter = ShrinkDatabase.build(ctx)
            try {
                assertEquals(0, dbAfter.jobQueueDao().count())
            } finally {
                dbAfter.close()
            }
            assertTrue("staging должен быть очищен", File(ctx.cacheDir, "jobs").walkTopDown().none { it.name.contains(".shrink-part") })
        } finally {
            E2ETestSupport.cleanup(listOf(photo), outputs, scenario)
        }
    }
}
