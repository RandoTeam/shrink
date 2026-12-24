package dev.randoteam.shrink

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.randoteam.shrink.data.power.AndroidBatteryTemperatureSource
import dev.randoteam.shrink.data.power.BatteryTemperatureSource
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.data.power.ThermalController
import dev.randoteam.shrink.data.power.ThermalMonitor
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Instrumented ThermalControlTest (API 37, шаг 37): реальные Rust-решения pause/stay/resume
 * через ThermalController, fake-источник температуры, clamp опроса ≤5 с и честный Unavailable.
 */
@RunWith(AndroidJUnit4::class)
class ThermalControlTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
    private val controller = ThermalController()

    @After
    fun restorePolicy() {
        CoreBridge.resetThermalPolicy(ThermalConfig(enabled = false))
    }

    @Test
    fun rustThermalDecisionsDrivePauseStayResumeFromFakeSource() {
        val config = ThermalConfig(enabled = true, stopC = 45, resumeOverride = false)
        val status = controller.reset(config)
        assertTrue(status.valid)
        assertEquals(42, status.resumeCelsius)

        val pause = controller.evaluate(TemperatureReading.Available(452), config)
        assertNotNull(pause)
        assertEquals("pause", pause!!.decision)
        assertTrue(pause.paused)
        assertNull(pause.error)

        val stay = controller.evaluate(TemperatureReading.Available(440), config)
        assertEquals("stay", stay!!.decision)
        assertTrue(stay.paused)

        val resume = controller.evaluate(TemperatureReading.Available(420), config)
        assertEquals("resume", resume!!.decision)
        assertFalse(resume.paused)

        // Ручной override проверяется Rust-валидацией.
        val invalid = controller.reset(ThermalConfig(enabled = true, stopC = 45, resumeOverride = true, resumeC = 45))
        assertFalse(invalid.valid)
        assertNotNull(invalid.error)
        controller.reset(ThermalConfig(enabled = false))
    }

    @Test
    fun fakeMonitorPublishesReadingAndClampsInterval() {
        var reading: TemperatureReading = TemperatureReading.Available(415)
        val fake = object : BatteryTemperatureSource {
            override fun read(): TemperatureReading = reading
        }
        val received = mutableListOf<TemperatureReading>()
        val monitor = ThermalMonitor(context, fake, pollIntervalMs = 30_000L, onReading = { received += it })
        assertTrue(monitor.effectivePollIntervalMs <= 5_000L)
        monitor.start()
        try {
            assertEquals(TemperatureReading.Available(415), monitor.latest)
            reading = TemperatureReading.Unavailable("fake unavailable")
            monitor.pollOnce()
            assertEquals(TemperatureReading.Unavailable("fake unavailable"), monitor.latest)
            assertTrue(received.size >= 2)
            val result = controller.evaluate(monitor.latest, ThermalConfig(enabled = true))
            assertNull("недоступный датчик не должен изобретать температуру", result)
            assertTrue(controller.lastNote!!.contains(AppText.str(R.string.l10n_0024).substringBefore("%").trim()))
        } finally {
            monitor.stop()
        }
    }

    @Test
    fun realBatterySourceIsHonestOnEmulator() {
        val reading = AndroidBatteryTemperatureSource(context).read()
        when (reading) {
            is TemperatureReading.Available -> assertTrue(reading.tenths in AndroidBatteryTemperatureSource.VALID_TENTHS)
            is TemperatureReading.Unavailable -> assertTrue(reading.reason.isNotBlank())
        }
    }
}
