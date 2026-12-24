package dev.randoteam.shrink

import android.net.Uri
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.randoteam.shrink.core.convertVideo
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Instrumented сравнение (шаг 44): Rust PSNR/SSIM по реальным URI и Media3-воспроизведение AV1. */
@RunWith(AndroidJUnit4::class)
class CompareMetricsE2ETest {
    private val ctx = E2ETestSupport.context()
    private val inst = InstrumentationRegistry.getInstrumentation()

    @Test
    fun photoMetricsFromRustOverUrisAndIdenticalFrameCase() {
        val dir = E2ETestSupport.stagingRoot()
        val png = File(dir, "before.png").apply { writeBytes(E2ETestSupport.asset("photo64.png")) }
        val jpg = File(dir, "after.jpg").apply { writeBytes(E2ETestSupport.asset("photo64.jpg")) }
        try {
            val identical = CoreBridge.compareMetricsForUris(ctx, Uri.fromFile(png), Uri.fromFile(png), "photo", width = 64, height = 48)
            assertNull("error=${identical.error}", identical.error)
            assertTrue(identical.identical)
            assertEquals(64, identical.width)
            assertEquals(48, identical.height)
            assertEquals(1.0, identical.ssim, 1e-9)
            assertNull(identical.psnrDb)
            assertEquals(0L, identical.comparedPixels - 64L * 48L)

            val diff = CoreBridge.compareMetricsForUris(ctx, Uri.fromFile(png), Uri.fromFile(jpg), "photo", width = 64, height = 48)
            assertNull("error=${diff.error}", diff.error)
            assertFalse(diff.identical)
            assertEquals(64, diff.width)
            assertEquals(48, diff.height)
            assertTrue("ssim=${diff.ssim}", diff.ssim in -1.0..1.0 && diff.ssim < 1.0)
            assertNotNull("psnr должен быть конечным для разных кадров", diff.psnrDb)
            assertTrue("psnr=${diff.psnrDb}", diff.psnrDb!! in 0.0..120.0)
            assertTrue("mad=${diff.meanAbsDiff}", diff.meanAbsDiff > 0.0)
            assertEquals(64L * 48L, diff.comparedPixels)

            // Несовпадение размеров кадра — честная ошибка валидации, не выдуманные метрики.
            val big = File(dir, "big.jpg").apply { writeBytes(E2ETestSupport.asset("queue-photo.jpg")) }
            val mismatch = CoreBridge.compareMetricsForUris(ctx, Uri.fromFile(png), Uri.fromFile(big), "photo")
            assertNotNull("ожидалась ошибка разных размеров", mismatch.error)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun videoMetricsAndMedia3Av1PlaybackOnEmulator() {
        val dir = E2ETestSupport.stagingRoot()
        val input = File(dir, "video-in.mp4").apply { writeBytes(E2ETestSupport.asset("tiny-video.mp4")) }
        val av1 = File(dir, "video-out-av1.mp4")
        val cfg = E2ETestSupport.tinyVideoConfig().copy(tenBit = false, filmGrain = 0, deband = false)
        var player: ExoPlayer? = null
        try {
            val request = JSONObject()
                .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
                .put("input_path", input.absolutePath)
                .put("output_path", av1.absolutePath)
                .put("settings", CoreBridge.videoSettingsJson(cfg))
                .put("threads", 1)
                .put("soc_profile", "generic")
                .put("input_width", 32)
                .put("input_height", 24)
            val converted = JSONObject(convertVideo(request.toString()))
            assertTrue(converted.getLong("bytes") > 0)
            assertTrue(av1.isFile)

            val metrics = CoreBridge.compareMetricsForUris(ctx, Uri.fromFile(input), Uri.fromFile(av1), "video", width = 32, height = 24)
            assertNull("video error=${metrics.error}", metrics.error)
            assertEquals(32, metrics.width)
            assertEquals(24, metrics.height)
            assertEquals(32L * 24L, metrics.comparedPixels)
            assertTrue("ssim=${metrics.ssim}", metrics.ssim in -1.0..1.0)
            assertTrue("mad=${metrics.meanAbsDiff}", metrics.meanAbsDiff >= 0.0)
            assertNotNull("psnr должен быть конечным", metrics.psnrDb)

            // Media3 ExoPlayer: реальная подготовка и воспроизведение AV1-файла.
            var state = Player.STATE_IDLE
            var errorText: String? = null
            inst.runOnMainSync {
                val p = ExoPlayer.Builder(ctx).build()
                player = p
                p.setMediaItem(MediaItem.fromUri(Uri.fromFile(av1)))
                p.prepare()
            }
            val deadline = System.currentTimeMillis() + 12_000
            while (System.currentTimeMillis() < deadline) {
                inst.runOnMainSync {
                    val p = player
                    if (p != null) {
                        state = p.playbackState
                        p.playerError?.let { errorText = "${it.errorCodeName}: ${it.message}" }
                    }
                }
                if (state == Player.STATE_READY || errorText != null || state == Player.STATE_ENDED) break
                Thread.sleep(100)
            }
            assertNull("AV1 не поддерживается системным декодером эмулятора: $errorText (state=$state)", errorText)
            assertEquals("ожидалось состояние READY для AV1 playback: $errorText", Player.STATE_READY, state)
            inst.runOnMainSync { player?.playWhenReady = true }
            Thread.sleep(900)
            var position = 0L
            inst.runOnMainSync {
                val p = player
                position = p?.currentPosition ?: 0L
                p?.playWhenReady = false
            }
            assertTrue("позиция воспроизведения AV1 должна продвинуться: $position", position > 0L)
        } finally {
            inst.runOnMainSync { runCatching { player?.release() } }
            dir.deleteRecursively()
        }
    }
}
