package dev.randoteam.shrink

import dev.randoteam.shrink.ui.compare.bitrateKbps
import dev.randoteam.shrink.ui.compare.formatMetric
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class CompareFormattingTest {
    @Test
    fun bitrateAndMetricFormattingAreDeterministic() {
        assertNull(bitrateKbps(1000, 0))
        assertEquals(8000.0, bitrateKbps(1_000_000, 1000)!!, 1e-6)
        assertEquals("38.24 дБ", formatMetric(38.241, "дБ"))
        assertEquals("0.9654", formatMetric(0.96543, "", 4))
        assertEquals("∞ (идентично)", formatMetric(null, "дБ"))
    }

    @Test
    fun formatMetricUsesRootLocale() {
        val text = formatMetric(1.5, "дБ")
        assertTrue(text.contains(".5") && text.contains("дБ"))
    }
}
