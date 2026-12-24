package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.core.resolveSocProfile
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Instrumented SocProfileTest (API 37, шаг 38): allowlist SoC, топология, тюнинг и рекомендации. */
@RunWith(AndroidJUnit4::class)
class SocProfileTest {
    private fun info(model: String, hardware: String, board: String, freqs: List<Int>, caps: List<Int>): String {
        val f = org.json.JSONArray(); freqs.forEach { f.put(it) }
        val c = org.json.JSONArray(); caps.forEach { c.put(it) }
        return JSONObject()
            .put("soc_model", model)
            .put("hardware", hardware)
            .put("board", board)
            .put("manufacturer", "test")
            .put("logical_cores", 8)
            .put("max_freq_khz", f)
            .put("capacities", c)
            .toString()
    }

    @Test
    fun eliteAndGen3AndGenericAreResolvedInRust() {
        val elite = JSONObject(resolveSocProfile(info("SM8750", "qcom", "sun", listOf(1_800_000, 1_800_000, 1_800_000, 1_800_000, 2_400_000, 2_400_000, 4_000_000, 4_000_000), listOf(400, 400, 400, 400, 768, 768, 1024, 1024))))
        assertEquals("snapdragon8_elite", elite.getString("profile"))
        assertEquals(6, elite.getJSONObject("tuning").getInt("max_photo_workers"))
        assertEquals("fast", elite.getJSONObject("tuning").getString("recommended_power_mode"))
        assertFalse(elite.getJSONObject("tuning").getBoolean("is_big_little"))
        assertEquals(5, elite.getJSONObject("thread_plan").getJSONArray("levels").length())

        val gen3 = JSONObject(resolveSocProfile(info("SM8650", "qcom", "pineapple", emptyList(), emptyList())))
        assertEquals("snapdragon8_gen3", gen3.getString("profile"))
        assertEquals(4, gen3.getJSONObject("tuning").getInt("max_photo_workers"))
        assertEquals("balanced", gen3.getJSONObject("tuning").getString("recommended_power_mode"))

        val generic = JSONObject(resolveSocProfile(info("goldfish", "ranchu", "goldfish", emptyList(), emptyList())))
        assertEquals("generic", generic.getString("profile"))
        assertEquals(4, generic.getJSONObject("tuning").getInt("max_photo_workers"))
    }

    @Test
    fun emulatorResolvesGenericWithThreadPlan() {
        val resolved = CoreBridge.resolveSoc()
        assertEquals("generic", resolved.profileKey)
        assertEquals(4, resolved.maxPhotoWorkers)
        assertNull(resolved.error)
        assertEquals(5, resolved.threadLevels.size)
        val threads = resolved.threadLevels.map { it.threads }
        assertEquals(5, threads.size)
        assertEquals(1, threads.first())
        assertTrue(threads.zipWithNext { a, b -> a <= b }.all { it })
        assertEquals(Runtime.getRuntime().availableProcessors().coerceAtLeast(1), threads.last())
        assertNotNull(resolved.displayName)
        assertTrue(resolved.notes.isNotEmpty() || resolved.maxFreqKhz.isNotEmpty())
    }
}
