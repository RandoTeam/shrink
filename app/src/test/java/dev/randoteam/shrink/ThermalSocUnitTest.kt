package dev.randoteam.shrink

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.power.AndroidBatteryTemperatureSource
import dev.randoteam.shrink.data.power.BatteryTemperatureSource
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.data.power.ThermalController
import dev.randoteam.shrink.data.power.ThermalMonitor
import dev.randoteam.shrink.data.soc.SocInfoReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import java.nio.file.Files

@RunWith(RobolectricTestRunner::class)
class ThermalSocUnitTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun sysfsReaderParsesFrequenciesCapacitiesAndOnlineList() {
        val root = Files.createTempDirectory("shrink-soc").toFile()
        fun write(rel: String, text: String) {
            val f = File(root, rel)
            f.parentFile.mkdirs()
            f.writeText(text)
        }
        write("cpu0/cpufreq/cpuinfo_max_freq", "1800000\n")
        write("cpu0/cpu_capacity", "400")
        write("cpu1/cpufreq/cpuinfo_max_freq", "2800000\n")
        write("cpu1/cpu_capacity", "1024")
        write("cpu2/topology/cpu_capacity", "768")
        write("online", "0-1\n")
        val obs = SocInfoReader.read(root)
        assertEquals(listOf(1_800_000, 2_800_000), obs.maxFreqKhz)
        assertEquals(listOf(400, 1024, 768), obs.capacities)
        assertEquals(listOf(0, 1), obs.onlineCores)
        assertEquals(2, obs.onlineCount)
        assertTrue(obs.notes.any { it.contains("online") })

        // Недоступный корень -> честные пустые списки и заметка.
        val missing = SocInfoReader.read(File(root, "missing"))
        assertTrue(missing.maxFreqKhz.isEmpty())
        assertTrue(missing.capacities.isEmpty())
        assertTrue(missing.notes.isNotEmpty())
        root.deleteRecursively()
    }

    @Test
    fun parseOnlineHandlesRangesAndRejectsGarbage() {
        assertEquals(listOf(0, 1, 2, 3, 5, 7, 8), SocInfoReader.parseOnline("0-3,5,7-8"))
        assertNull(SocInfoReader.parseOnline(""))
        assertNull(SocInfoReader.parseOnline("2-1"))
        assertNull(SocInfoReader.parseOnline("a-b"))
    }

    @Test
    fun temperatureFormattingAndUnavailableAreHonest() {
        assertEquals("42.5 °C", AndroidBatteryTemperatureSource.formatCelsius(425))
        assertEquals("0.5 °C", AndroidBatteryTemperatureSource.formatCelsius(5))
        val unavailable = TemperatureReading.Unavailable("нет датчика")
        assertTrue(unavailable.reason.contains("датчика"))
        val source: BatteryTemperatureSource = AndroidBatteryTemperatureSource(context)
        val reading = source.read()
        if (reading is TemperatureReading.Available) {
            assertTrue(reading.tenths in AndroidBatteryTemperatureSource.VALID_TENTHS)
        } else {
            assertTrue((reading as TemperatureReading.Unavailable).reason.isNotBlank())
        }
    }

    @Test
    fun monitorClampsPollIntervalAndPublishesSourceReadingWithoutSensor() {
        val fake = object : BatteryTemperatureSource {
            override fun read(): TemperatureReading = TemperatureReading.Available(425)
        }
        val received = mutableListOf<TemperatureReading>()
        val monitor = ThermalMonitor(context, fake, pollIntervalMs = 60_000L, onReading = { received += it })
        assertEquals(5_000L, monitor.effectivePollIntervalMs)
        monitor.start()
        try {
            assertTrue(received.contains(TemperatureReading.Available(425)))
            assertEquals(TemperatureReading.Available(425), monitor.latest)
            val fast = ThermalMonitor(context, fake, pollIntervalMs = 50L)
            assertEquals(100L, fast.effectivePollIntervalMs)
        } finally {
            monitor.stop()
        }
    }

    @Test
    fun controllerReportsUnavailableInsteadOfFabricatingTemperature() {
        val controller = ThermalController()
        val cfg = ThermalConfig(enabled = true, stopC = 45)
        val result = controller.evaluate(TemperatureReading.Unavailable("sticky broadcast недоступен"), cfg)
        assertNull(result)
        assertNotNull(controller.lastNote)
        assertTrue(controller.lastNote!!.contains("недоступен"))
        // При выключенной политике датчик не требуется и не даёт ошибку.
        assertNull(controller.evaluate(TemperatureReading.Available(425), ThermalConfig(enabled = false)))
        assertNull(controller.lastNote)
    }
}
