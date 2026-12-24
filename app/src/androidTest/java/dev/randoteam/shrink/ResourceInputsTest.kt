package dev.randoteam.shrink

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.randoteam.shrink.data.soc.MemoryProbe
import dev.randoteam.shrink.data.soc.SocInfoReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Instrumented ResourceInputsTest (шаг 38): RAM/onTrimMemory, sysfs, 5 ступеней мощности. */
@RunWith(AndroidJUnit4::class)
class ResourceInputsTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun ramAndTrimInputsAreMeasuredAndFeedRustFlow() {
        val avail = MemoryProbe.availableRamBytes(context)
        assertNotNull("ActivityManager.MemoryInfo должен вернуть availMem", avail)
        assertTrue(avail!! > 0)
        MemoryProbe.noteTrim(40)
        assertTrue(MemoryProbe.rememberTrimLevel(context) >= 40)
        val cores = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)
        val regular = CoreBridge.photoFlow(AppSettings(powerMode = 3, smartPhoto = true), cores, avail, null, 6, 12_000_000, PhotoConfig(), SocProfile.GENERIC, false)
        val off = CoreBridge.photoFlow(AppSettings(powerMode = 5, smartPhoto = false), cores, avail, null, 6, 12_000_000, PhotoConfig(), SocProfile.GENERIC, false)
        val lowRam = CoreBridge.photoFlow(AppSettings(powerMode = 5, smartPhoto = true), cores, 1L, 425, 6, 12_000_000, PhotoConfig(), SocProfile.GENERIC, false)
        assertTrue(regular.workers in 1..cores)
        assertEquals(1, off.workers)
        assertEquals("smart_off", off.limiting)
        assertEquals(1, lowRam.workers)
        assertEquals("ram", lowRam.limiting)
    }

    @Test
    fun sysfsObservationsNeverCrashAndOnlineParsingWorks() {
        val obs = SocInfoReader.read()
        assertNotNull(obs)
        assertTrue(obs.notes.isNotEmpty() || obs.maxFreqKhz.isNotEmpty())
        assertEquals(listOf(0, 1, 2, 3), SocInfoReader.parseOnline("0-3"))
    }

    @Test
    fun fivePowerLevelsProduceMonotonicThreadBudgets() {
        val cores = Runtime.getRuntime().availableProcessors().coerceAtLeast(1)
        val threads = (1..5).map { CoreBridge.powerThreads(it, cores) }
        assertEquals(1, threads[0])
        assertTrue(threads.zipWithNext { a, b -> a <= b }.all { it })
        assertTrue(threads.last() <= cores)
    }
}
