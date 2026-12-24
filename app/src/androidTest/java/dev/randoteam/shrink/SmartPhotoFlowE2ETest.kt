package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** E2E умного фото-потока (шаги 40/49): Rust-решения с fake RAM/темп и реальный сервис 6 фото. */
@RunWith(AndroidJUnit4::class)
class SmartPhotoFlowE2ETest {
    private val ctx = E2ETestSupport.context()
    private val cores = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)

    @Test
    fun fakeInputsProduceExpectedRustFlowDecisions() {
        val fourGb = 4L * 1024 * 1024 * 1024
        val twelveMp = 12_000_000L
        val balanced = CoreBridge.photoFlow(
            AppSettings(powerMode = 3, smartPhoto = true), 8, fourGb, 350, 6, twelveMp,
            PhotoConfig(), SocProfile.GENERIC, false,
        )
        assertEquals(4, balanced.workers)
        assertEquals(1, balanced.threadsPerWorker)
        assertEquals(4, balanced.cpuLimit)
        assertEquals(4, balanced.socLimit)

        val smartOff = CoreBridge.photoFlow(
            AppSettings(powerMode = 5, smartPhoto = false), 8, fourGb, 350, 6, twelveMp,
            PhotoConfig(), SocProfile.GENERIC, false,
        )
        assertEquals(1, smartOff.workers)
        assertEquals("smart_off", smartOff.limiting)
        assertEquals(smartOff.cpuLimit, smartOff.threadsPerWorker)

        val thermalPaused = CoreBridge.photoFlow(
            AppSettings(powerMode = 5, smartPhoto = true), 8, fourGb, 450, 6, twelveMp,
            PhotoConfig(), SocProfile.GENERIC, true,
        )
        assertEquals(0, thermalPaused.workers)
        assertEquals("thermal_pause", thermalPaused.limiting)

        val lowRam = CoreBridge.photoFlow(
            AppSettings(powerMode = 5, smartPhoto = true), 8, 1L, 250, 6, twelveMp,
            PhotoConfig(), SocProfile.GENERIC, false,
        )
        assertEquals(1, lowRam.workers)
        assertEquals("ram", lowRam.limiting)

        val economy = CoreBridge.photoFlow(
            AppSettings(powerMode = 1, smartPhoto = true), 8, fourGb, 250, 6, twelveMp,
            PhotoConfig(), SocProfile.GENERIC, false,
        )
        assertEquals(1, economy.workers)
        assertEquals("cpu", economy.limiting)

        val elite = CoreBridge.photoFlow(
            AppSettings(powerMode = 5, smartPhoto = true), 8, fourGb, 250, 8, twelveMp,
            PhotoConfig(), SocProfile.SNAPDRAGON_8_ELITE, false,
        )
        assertEquals(6, elite.workers)
        assertEquals(6, elite.socLimit)
        assertEquals("soc", elite.limiting)
    }

    @Test
    fun serviceSixPhotosSmartOnMultiWorkerThenSmartOffSingleWorker() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val inputs = (0 until 6).map { i ->
            E2ETestSupport.stage(
                "photo64.png", "smart-$stamp-$i.png", 850000L + (stamp % 1000) * 10 + i,
                MediaKind.PHOTO, "Pictures/Smart", "Smart", 64, 48, 0, "image/png", "png", root,
            )
        }
        val outputs = mutableListOf<String?>()
        val photoCfg = PhotoConfig(codec = PhotoCodec.WEBP, quality = 70, effort = 2)
        try {
            val onPlan = ConversionPlan(inputs.map { it.entry }, photoCfg, VideoConfig(), AppSettings(powerMode = 5, smartPhoto = true), emptyMap())
            E2ETestSupport.startPlan(ctx, onPlan)
            var observedActiveViolations = 0
            E2ETestSupport.waitUntil(90_000, "smart-on задание не завершилось") {
                val s = E2ETestSupport.snapshot()
                assertTrue("overallPercent>100", s.overallPercent <= 100)
                if (s.running && s.activeWorkers > s.workers) observedActiveViolations++
                s.finished && !s.running
            }
            val onFinal = E2ETestSupport.waitFinished(ctx, 20_000)
            assertEquals(0, observedActiveViolations)
            assertEquals(E2ETestSupport.describe(onFinal), 6, onFinal.succeeded)
            assertEquals(0, onFinal.failed)
            val expectedOnWorkers = minOf(cores, 4).coerceAtLeast(1)
            assertEquals("workers=${onFinal.workers} cores=$cores", expectedOnWorkers, onFinal.workers)
            if (cores >= 2) assertTrue("умный режим должен дать >1 воркера", onFinal.workers >= 2)
            assertTrue("limitReason должен содержать причину Rust: ${onFinal.limitReason}", onFinal.limitReason.isNotBlank())
            outputs += onFinal.items.map { it.outputUri }

            val offPlan = ConversionPlan(inputs.map { it.entry }, photoCfg, VideoConfig(), AppSettings(powerMode = 5, smartPhoto = false), emptyMap())
            E2ETestSupport.startPlan(ctx, offPlan)
            val offFinal = E2ETestSupport.waitFinished(ctx, 90_000)
            assertEquals(E2ETestSupport.describe(offFinal), 6, offFinal.succeeded)
            assertEquals(0, offFinal.failed)
            assertEquals("smart off должен дать 1 воркер", 1, offFinal.workers)
            assertTrue("причина smart_off должна прийти из Rust: ${offFinal.limitReason}", offFinal.limitReason.contains("выключен") || offFinal.limitReason.contains("1"))
            outputs += offFinal.items.map { it.outputUri }
            // Решение flow сохраняется в истории задания.
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == inputs.first().entry.name } && r.status == "completed" }
            assertNotNull(record)
            assertEquals(6, record!!.succeeded)
        } finally {
            E2ETestSupport.cleanup(inputs, outputs, scenario)
        }
    }
}
