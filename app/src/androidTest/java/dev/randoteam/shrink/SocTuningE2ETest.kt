package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.core.convertVideo
import dev.randoteam.shrink.core.resolveSocProfile
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E SoC-тюнинга (шаги 41/49): инъекция Elite/Gen3/Generic в Rust-план и реальное AV1-кодирование с тюнингом. */
@RunWith(AndroidJUnit4::class)
class SocTuningE2ETest {
    private val ctx = E2ETestSupport.context()

    private fun socInfo(model: String, hardware: String, board: String): String {
        val freq = org.json.JSONArray().put(2_000_000).put(2_000_000).put(2_800_000).put(2_800_000).put(3_530_000).put(3_530_000).put(4_320_000).put(4_320_000)
        val caps = org.json.JSONArray().put(400).put(400).put(768).put(768).put(1024).put(1024).put(1024).put(1024)
        return JSONObject()
            .put("soc_model", model).put("hardware", hardware).put("board", board)
            .put("manufacturer", "test").put("logical_cores", 8)
            .put("max_freq_khz", freq).put("capacities", caps).toString()
    }

    @Test
    fun syntheticSocProfilesAndRealProfileRoundTrip() {
        val elite = JSONObject(resolveSocProfile(socInfo("SM8750", "qcom", "sun")))
        assertEquals("snapdragon8_elite", elite.getString("profile"))
        assertEquals(6, elite.getJSONObject("tuning").getInt("max_photo_workers"))
        assertEquals("fast", elite.getJSONObject("tuning").getString("recommended_power_mode"))
        assertEquals(5, elite.getJSONObject("thread_plan").getJSONArray("levels").length())

        val gen3 = JSONObject(resolveSocProfile(socInfo("SM8650", "qcom", "pineapple")))
        assertEquals("snapdragon8_gen3", gen3.getString("profile"))
        assertEquals(4, gen3.getJSONObject("tuning").getInt("max_photo_workers"))

        val generic = JSONObject(resolveSocProfile(socInfo("goldfish", "ranchu", "goldfish")))
        assertEquals("generic", generic.getString("profile"))
        val actual = CoreBridge.resolveSoc()
        assertEquals("generic", actual.profileKey)
        assertEquals(4, actual.maxPhotoWorkers)
        assertEquals(5, actual.threadLevels.size)

        val fourGb = 4L * 1024 * 1024 * 1024
        val eliteFlow = CoreBridge.photoFlow(AppSettings(powerMode = 5, smartPhoto = true), 8, fourGb, 250, 8, 12_000_000, PhotoConfig(), SocProfile.SNAPDRAGON_8_ELITE, false)
        val genericFlow = CoreBridge.photoFlow(AppSettings(powerMode = 5, smartPhoto = true), 8, fourGb, 250, 8, 12_000_000, PhotoConfig(), SocProfile.GENERIC, false)
        assertEquals(6, eliteFlow.workers)
        assertEquals(6, eliteFlow.socLimit)
        assertEquals(4, genericFlow.workers)
        assertEquals(4, genericFlow.socLimit)
    }

    @Test
    fun realAv1EncodingWithEliteAndGenericProfilesOnAndroid() {
        val dir = E2ETestSupport.stagingRoot()
        val input = File(dir, "soc-in.mp4").apply { writeBytes(E2ETestSupport.asset("tiny-video.mp4")) }
        val cfg = E2ETestSupport.tinyVideoConfig().copy(tenBit = false, filmGrain = 0, deband = false)
        val outputs = listOf(File(dir, "elite.mp4"), File(dir, "generic.mp4"))
        try {
            for ((index, profile) in listOf("snapdragon8_elite", "generic").withIndex()) {
                val request = JSONObject()
                    .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
                    .put("input_path", input.absolutePath)
                    .put("output_path", outputs[index].absolutePath)
                    .put("settings", CoreBridge.videoSettingsJson(cfg))
                    .put("threads", 2)
                    .put("soc_profile", profile)
                    .put("input_width", 32)
                    .put("input_height", 24)
                val result = JSONObject(convertVideo(request.toString()))
                assertTrue("bytes=${result.optLong("bytes")}", result.getLong("bytes") > 0)
                assertEquals("svt_av1", result.getString("encoder"))
                val probe = E2ETestSupport.probeVideo(outputs[index]).getJSONObject("probe")
                assertEquals("av1", probe.getString("video_codec"))
                assertNotNull(probe.getString("pix_fmt"))
                assertEquals(32, probe.getInt("width"))
                assertEquals(24, probe.getInt("height"))
            }
        } finally {
            dir.deleteRecursively()
        }
    }
}
