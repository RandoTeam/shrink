package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** E2E ступеней мощности (шаги 41/49): 1 и 5 реально запускают видео-задание с бюджетом потоков Rust. */
@RunWith(AndroidJUnit4::class)
class PowerModeE2ETest {
    private val ctx = E2ETestSupport.context()
    private val cores = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)

    @Test
    fun economyAndMaximumPowerModesRunVideoWithExpectedThreadBudget() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("tiny-video.mp4", "e2e-$stamp-power.mp4", 870000L + (stamp % 10000), MediaKind.VIDEO, "Movies/E2E", "E2E", 32, 24, 600, "video/mp4", "mp4")
        val outputs = mutableListOf<String?>()
        val cfg = E2ETestSupport.tinyVideoConfig().copy(tenBit = false, filmGrain = 0, deband = false)
        try {
            val economyPlan = ConversionPlan(listOf(input.entry), PhotoConfig(), cfg, AppSettings(powerMode = 1, smartPhoto = false), emptyMap())
            E2ETestSupport.startPlan(ctx, economyPlan)
            val economyFinal = E2ETestSupport.waitFinished(ctx, 120_000)
            assertEquals(E2ETestSupport.describe(economyFinal), 1, economyFinal.succeeded)
            assertEquals(
                "power=1: ожидался бюджет 1 потока",
                AppText.str(R.string.l10n_0027, 1),
                economyFinal.limitReason,
            )
            outputs += economyFinal.items.map { it.outputUri }
            assertNotNull(economyFinal.items.single().outputUri)

            val maxPlan = ConversionPlan(listOf(input.entry), PhotoConfig(), cfg, AppSettings(powerMode = 5, smartPhoto = true), emptyMap())
            E2ETestSupport.startPlan(ctx, maxPlan)
            val maxFinal = E2ETestSupport.waitFinished(ctx, 120_000)
            assertEquals(E2ETestSupport.describe(maxFinal), 1, maxFinal.succeeded)
            assertEquals(
                "power=5: ожидался бюджет $cores поток(ов)",
                AppText.str(R.string.l10n_0027, cores),
                maxFinal.limitReason,
            )
            outputs += maxFinal.items.map { it.outputUri }
            assertNotNull(maxFinal.items.single().outputUri)
            // Прямая проверка таблицы бюджета потоков Rust для всех 5 ступеней.
            for (mode in 1..5) {
                val t = CoreBridge.powerThreads(mode, cores)
                assertTrue(t in 1..cores)
                assertEquals(true, CoreBridge.updatePowerMode(mode))
            }
            // Возвращаем ступень по умолчанию для последующих заданий контроллера.
            CoreBridge.updatePowerMode(3)
        } finally {
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }
}
