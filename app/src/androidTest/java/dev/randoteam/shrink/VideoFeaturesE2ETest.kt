package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E дополнений видео (шаг 41): MKV с 2 аудио + субтитрами + главами, Preserve и блокировка HDR10+. */
@RunWith(AndroidJUnit4::class)
class VideoFeaturesE2ETest {
    private val ctx = E2ETestSupport.context()

    private fun plan(entries: List<MediaEntry>, cfg: VideoConfig, policies: Map<String, FeaturePolicy>, features: Map<Long, List<String>>) =
        CoreBridge.videoFeaturePlan(entries, features, cfg, policies)

    @Test
    fun mkvMultiAudioSubtitlesChaptersPreservedThroughService() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("multifeature.mkv", "e2e-$stamp-multi.mkv", 930001L + (stamp % 10000), MediaKind.VIDEO, "Movies/Features", "Features", 160, 120, 1200, "video/x-matroska", "mkv")
        val outputs = mutableListOf<String?>()
        val cfg = E2ETestSupport.tinyVideoConfig().copy(container = VideoContainer.MKV, tenBit = false, filmGrain = 0, deband = false, audio = AudioCodec.COPY)
        val settings = AppSettings(powerMode = 2, smartPhoto = false, thermal = ThermalConfig())
        val plan = ConversionPlan(listOf(input.entry), PhotoConfig(), cfg, settings, emptyMap())
        var verify: File? = null
        try {
            val features = mapOf(input.entry.id to listOf("multi_audio_tracks", "subtitles", "chapters"))
            val featurePlan = plan(listOf(input.entry), cfg, emptyMap(), features)
            assertTrue("Preserve MKV с 2 аудио/субтитрами/главами должен быть разрешён: ${featurePlan.reasons}", featurePlan.allowed)
            val entry = featurePlan.entries.firstOrNull { it.feature == "multi_audio_tracks" }
            assertNotNull(entry)
            assertEquals("preserve", entry!!.policy)

            E2ETestSupport.startPlan(ctx, plan)
            val final = E2ETestSupport.waitFinished(ctx, 150_000)
            assertEquals(E2ETestSupport.describe(final), 1, final.succeeded)
            assertEquals(0, final.failed)
            val item = final.items.single()
            val uri = item.outputUri
            assertNotNull(uri)
            outputs += uri
            verify = E2ETestSupport.copyUriToFile(ctx, uri!!, File(E2ETestSupport.stagingRoot(), "verify-features.mkv"))
            val probe = E2ETestSupport.probeVideo(verify).getJSONObject("probe")
            assertEquals("av1", probe.getString("video_codec"))
            assertTrue("ожидался mkv: $probe", probe.getString("format").contains("matroska"))
            assertEquals("должны сохраниться 2 аудиодорожки", 2, probe.getInt("audio_streams"))
            assertEquals("должен сохраниться субтитр", 1, probe.getInt("subtitle_streams"))
            assertTrue("главы должны сохраниться: $probe", probe.getInt("chapters") >= 1)
        } finally {
            verify?.parentFile?.deleteRecursively()
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }

    @Test
    fun hdr10PlusPreserveIsBlockedAndRemoveIsAllowedByRustPlan() {
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("tiny-video.mp4", "hdr-$stamp.mp4", 931001L, MediaKind.VIDEO, "Movies/Features", "Features", 32, 24, 600, "video/mp4", "mp4")
        val cfg = E2ETestSupport.tinyVideoConfig()
        val features = mapOf(input.entry.id to listOf("hdr10_plus"))
        try {
            val preserve = plan(listOf(input.entry), cfg, emptyMap(), features)
            assertFalse("HDR10+ Preserve должен блокироваться", preserve.allowed)
            val row = preserve.entries.first { it.feature == "hdr10_plus" }
            assertEquals("incompatible", row.compatible)
            assertTrue("HDR10+ Preserve должен быть blocked: ${row.outcome}", row.outcome == "blocked")

            val remove = plan(listOf(input.entry), cfg, mapOf("hdr10_plus" to FeaturePolicy.REMOVE), features)
            assertTrue("HDR10+ Remove должен разрешаться: ${remove.reasons}", remove.allowed)
            val removedRow = remove.entries.first { it.feature == "hdr10_plus" }
            assertEquals("removed", removedRow.outcome)
            assertEquals("remove", removedRow.policy)
            val json = JSONObject().put("row", removedRow.feature)
            assertEquals("hdr10_plus", json.getString("row"))
        } finally {
            E2ETestSupport.cleanup(listOf(input), emptyList(), null)
        }
    }

    @Test
    fun hdr10TenBitSourcePreservedToAv1TenBitThroughService() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage(
            "hdr10.mp4", "e2e-$stamp-hdr10.mp4", 932001L + (stamp % 10000),
            MediaKind.VIDEO, "Movies/Hdr", "Hdr", 64, 48, 1000, "video/mp4", "mp4",
        )
        val outputs = mutableListOf<String?>()
        val cfg = E2ETestSupport.tinyVideoConfig().copy(tenBit = true, container = VideoContainer.MP4)
        val plan = ConversionPlan(listOf(input.entry), PhotoConfig(), cfg, AppSettings(powerMode = 3, smartPhoto = true), emptyMap())
        var verify: File? = null
        try {
            val probed = E2ETestSupport.probeVideo(input.file).getJSONArray("features")
            val features = (0 until probed.length()).map { probed.getString(it) }
            assertTrue("HDR10 не распознан на Android probe: $features", features.contains("hdr10"))
            val featurePlan = plan(listOf(input.entry), cfg, emptyMap(), mapOf(input.entry.id to features))
            assertTrue("HDR10 10-bit Preserve должен быть разрешён: ${featurePlan.reasons}", featurePlan.allowed)
            E2ETestSupport.startPlan(ctx, plan)
            val final = E2ETestSupport.waitFinished(ctx, 180_000)
            assertEquals(E2ETestSupport.describe(final), 1, final.succeeded)
            assertEquals(0, final.failed)
            val uri = final.items.single().outputUri
            assertNotNull(uri)
            outputs += uri
            verify = E2ETestSupport.copyUriToFile(ctx, uri!!, File(E2ETestSupport.stagingRoot(), "verify-hdr10.mp4"))
            val probe = E2ETestSupport.probeVideo(verify).getJSONObject("probe")
            assertEquals("av1", probe.getString("video_codec"))
            assertTrue("ожидался 10-битный AV1: $probe", probe.getString("pix_fmt").contains("10"))
            val outFeatures = E2ETestSupport.probeVideo(verify).getJSONArray("features")
            val outList = (0 until outFeatures.length()).map { outFeatures.getString(it) }
            assertTrue("HDR/color-теги должны сохраниться post-probe: $outList", outList.any { it == "hdr10" || it == "color_tags_mastering" })
        } finally {
            verify?.parentFile?.deleteRecursively()
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }
}
