package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E видео AV1 через сервис (шаг 41): фильтры/10-бит/зерно/deband, libffprobe post-probe, история. */
@RunWith(AndroidJUnit4::class)
class VideoConversionE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun serviceConvertsTinyVideoToAv1WithTenBitGrainAndDeband() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("tiny-video.mp4", "e2e-$stamp-video.mp4", 830000L + (stamp % 10000), MediaKind.VIDEO, "Movies/E2E", "E2E", 32, 24, 600, "video/mp4", "mp4")
        val outputs = mutableListOf<String?>()
        val cfg = E2ETestSupport.tinyVideoConfig()
        val plan = ConversionPlan(
            entries = listOf(input.entry),
            photo = PhotoConfig(),
            video = cfg,
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        var verify: File? = null
        try {
            E2ETestSupport.startPlan(ctx, plan)
            var maxPercent = 0
            E2ETestSupport.waitUntil(120_000, "видео-задание не завершилось") {
                val s = E2ETestSupport.snapshot()
                maxPercent = maxOf(maxPercent, s.overallPercent)
                assertTrue(s.overallPercent <= 100)
                s.finished && !s.running
            }
            val final = E2ETestSupport.waitFinished(ctx, 20_000)
            assertTrue(maxPercent in 0..100)
            assertEquals("видео должно завершиться успешно: ${E2ETestSupport.describe(final)}", 1, final.succeeded)
            assertEquals(0, final.failed)
            assertEquals(100, final.overallPercent)
            val item = final.items.single()
            assertEquals("succeeded", item.state)
            val uri = item.outputUri
            assertNotNull(uri)
            outputs += uri
            assertTrue(item.outputBytes > 0)
            verify = E2ETestSupport.copyUriToFile(ctx, uri!!, File(E2ETestSupport.stagingRoot(), "verify-av1.mp4"))
            val probe = E2ETestSupport.probeVideo(verify).getJSONObject("probe")
            assertEquals("av1", probe.getString("video_codec"))
            assertTrue("ожидался 10-битный pix_fmt: $probe", probe.getString("pix_fmt").contains("10"))
            assertTrue("ожидался mp4: $probe", probe.getString("format").contains("mp4"))
            assertEquals(32, probe.getInt("width"))
            assertEquals(24, probe.getInt("height"))
            assertTrue(probe.getLong("duration_ms") >= 500)
            assertEquals(1, probe.getInt("audio_streams"))
            assertTrue("не должно быть staging leftovers", File(ctx.cacheDir, "jobs").walkTopDown().none { it.name.contains(".shrink-part") })
            val record = E2ETestSupport.recordHistory(ctx) { r -> r.items.any { it.name == input.entry.name } }
            assertNotNull("нет записи истории видео", record)
            assertEquals("completed", record!!.status)
            assertEquals(1, record.succeeded)
            assertEquals("mp4", record.videoContainer)
        } finally {
            verify?.parentFile?.deleteRecursively()
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }
}
