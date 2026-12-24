package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Полный поток E2E (шаги 42/49): фото+видео в одном задании сервиса, публикация, история. */
@RunWith(AndroidJUnit4::class)
class FullFlowE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun mixedPhotoAndVideoPlanCompletesPublishesAndIsRecorded() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val photo = E2ETestSupport.stage("photo64.png", "full-$stamp-photo.png", 880001L + (stamp % 1000), MediaKind.PHOTO, "Pictures/Full", "Full", 64, 48, 0, "image/png", "png", root)
        val video = E2ETestSupport.stage("tiny-video.mp4", "full-$stamp-video.mp4", 880002L + (stamp % 1000), MediaKind.VIDEO, "Movies/Full", "Full", 32, 24, 600, "video/mp4", "mp4", root)
        val outputs = mutableListOf<String?>()
        val verifyFiles = mutableListOf<File>()
        val photoCfg = PhotoConfig(codec = PhotoCodec.WEBP, quality = 78, effort = 4)
        val videoCfg = E2ETestSupport.tinyVideoConfig().copy(tenBit = false, filmGrain = 0, deband = false)
        val settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig(), layoutMode = OutputLayoutMode.MIRROR)
        val plan = ConversionPlan(listOf(photo.entry, video.entry), photoCfg, videoCfg, settings, emptyMap())
        try {
            E2ETestSupport.startPlan(ctx, plan)
            var maxPercent = 0
            E2ETestSupport.waitUntil(120_000, "смешанное задание не завершилось") {
                val s = E2ETestSupport.snapshot()
                maxPercent = maxOf(maxPercent, s.overallPercent)
                assertTrue(s.overallPercent <= 100)
                s.finished && !s.running
            }
            val final = E2ETestSupport.waitFinished(ctx, 20_000)
            assertTrue(maxPercent in 0..100)
            assertEquals(E2ETestSupport.describe(final), 2, final.succeeded)
            assertEquals(0, final.failed)
            assertEquals(100, final.overallPercent)
            assertTrue(final.message.contains(AppText.str(R.string.l10n_0038).substringBefore("%")))
            assertTrue(final.savedBytes >= 0)
            val photoOut = final.items.first { it.entry.id == photo.entry.id }
            val videoOut = final.items.first { it.entry.id == video.entry.id }
            assertEquals("succeeded", photoOut.state)
            assertEquals("succeeded", videoOut.state)
            assertNotNull(photoOut.outputUri)
            assertNotNull(videoOut.outputUri)
            outputs += listOf(photoOut.outputUri, videoOut.outputUri)
            val photoRel = E2ETestSupport.mediaStoreRelativePath(ctx, photoOut.outputUri!!)
            val videoRel = E2ETestSupport.mediaStoreRelativePath(ctx, videoOut.outputUri!!)
            assertTrue("photo rel=$photoRel", photoRel!!.contains("Pictures/Shrink/Full/"))
            assertTrue("video rel=$videoRel", videoRel!!.contains("Movies/Shrink/Full/"))

            val photoFile = E2ETestSupport.copyUriToFile(ctx, photoOut.outputUri!!, File(E2ETestSupport.stagingRoot(), "full-photo.webp"))
            val videoFile = E2ETestSupport.copyUriToFile(ctx, videoOut.outputUri!!, File(E2ETestSupport.stagingRoot(), "full-video.mp4"))
            verifyFiles += photoFile
            verifyFiles += videoFile
            assertEquals("webp", E2ETestSupport.probePhoto(photoFile).getJSONObject("probe").getString("format"))
            assertEquals("av1", E2ETestSupport.probeVideo(videoFile).getJSONObject("probe").getString("video_codec"))

            val record = E2ETestSupport.recordHistory(ctx) { r ->
                r.items.any { it.name == photo.entry.name } && r.items.any { it.name == video.entry.name }
            }
            assertNotNull("общая запись истории не найдена", record)
            assertEquals("completed", record!!.status)
            assertEquals(2, record.totalItems)
            assertEquals(1, record.photos)
            assertEquals(1, record.videos)
            assertEquals(2, record.succeeded)
            assertEquals(0, record.failed)
            assertEquals(photoCfg.codec.ext, record.photoCodec)
            assertEquals(videoCfg.container.ext, record.videoContainer)
            assertNotNull(record.predictedExpectedBytes)
            assertTrue(record.items.all { it.outputUri != null })
        } finally {
            verifyFiles.map { it.parentFile }.distinct().forEach { runCatching { it?.deleteRecursively() } }
            E2ETestSupport.cleanup(listOf(photo, video), outputs, scenario)
        }
    }
}
