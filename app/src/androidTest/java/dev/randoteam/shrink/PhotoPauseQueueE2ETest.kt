package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** E2E паузы очереди фото (шаг 40): 3 фото, 1 воркер; пауза останавливает диспетчеризацию, resume завершает. */
@RunWith(AndroidJUnit4::class)
class PhotoPauseQueueE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun pauseOfThreePhotoQueueStopsDispatchAndResumeCompletes() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val inputs = (0 until 3).map { i ->
            E2ETestSupport.stage(
                "queue-photo.jpg", "queue-$stamp-$i.jpg", 920000L + (stamp % 1000) * 10 + i,
                MediaKind.PHOTO, "Pictures/Queue$i", "Queue$i", 1200, 900, 0, "image/jpeg", "jpg", root,
            )
        }
        val outputs = mutableListOf<String?>()
        // cpu-used=8 (effort=1) для AVIF, 1 воркер (smartPhoto=false + powerMode=1) — очередь из 3 фото.
        val plan = ConversionPlan(
            entries = inputs.map { it.entry },
            photo = PhotoConfig(codec = PhotoCodec.AVIF, quality = 55, effort = 1),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 1, smartPhoto = false, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        try {
            E2ETestSupport.startPlan(ctx, plan)
            E2ETestSupport.waitUntil(20_000, "первое фото не перешло в обработку") {
                val s = E2ETestSupport.snapshot()
                s.running && s.items.any { it.state == "running" }
            }
            E2ETestSupport.action(ctx, ConversionService.ACTION_PAUSE)
            E2ETestSupport.waitUntil(10_000, "пауза фото-очереди не применилась") {
                val s = E2ETestSupport.snapshot()
                s.userPaused
            }
            val atPause = E2ETestSupport.snapshot()
            val pendingAtPause = atPause.items.count { it.state == "pending" }
            val succeededAtPause = atPause.items.count { it.state == "succeeded" }
            assertTrue("ожидалось не менее 2 pending при 1 воркере: ${E2ETestSupport.describe(atPause)}", pendingAtPause >= 2)
            assertEquals(0, succeededAtPause)
            assertEquals("фото-воркеры: 1", 1, atPause.workers)
            Thread.sleep(900)
            val afterWait = E2ETestSupport.snapshot()
            assertTrue(afterWait.userPaused)
            assertEquals("pending не должны запускаться на паузе", pendingAtPause, afterWait.items.count { it.state == "pending" })
            assertEquals("на паузе не должно завершаться новых файлов", succeededAtPause, afterWait.items.count { it.state == "succeeded" })
            assertTrue("overallPercent=${afterWait.overallPercent}", afterWait.overallPercent <= 100)

            E2ETestSupport.action(ctx, ConversionService.ACTION_RESUME)
            E2ETestSupport.waitUntil(10_000, "resume фото-очереди не применился") {
                val s = E2ETestSupport.snapshot()
                !s.userPaused && (s.running || s.finished)
            }
            val final = E2ETestSupport.waitFinished(ctx, 180_000)
            assertEquals(E2ETestSupport.describe(final), 3, final.succeeded)
            assertEquals(0, final.failed)
            assertEquals(100, final.overallPercent)
            final.items.forEach { item ->
                assertEquals("succeeded", item.state)
                assertNotNull(item.outputUri)
                assertTrue(item.outputUri!!.startsWith("content://"))
                outputs += item.outputUri
            }
            assertTrue("staging должен быть очищен", java.io.File(ctx.cacheDir, "jobs").walkTopDown().none { it.name.contains(".shrink-part") })
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == inputs.first().entry.name } && r.items.size == 3 }
            assertNotNull(record)
            assertEquals("completed", record!!.status)
            assertTrue(record.pauseReason!!.contains("user"))
        } finally {
            E2ETestSupport.cleanup(inputs, outputs, scenario)
        }
    }
}
