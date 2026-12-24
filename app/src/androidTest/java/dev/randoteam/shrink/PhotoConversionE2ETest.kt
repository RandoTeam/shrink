package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.core.convertPhoto
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E фото через реальный ConversionService (шаг 40): PNG+JPEG→JPEG XL, прогресс, публикация, история. */
@RunWith(AndroidJUnit4::class)
class PhotoConversionE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun serviceConvertsPhotosToJxlPublishesAndRecordsHistory() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val photo1 = E2ETestSupport.stage("photo64.png", "e2e-$stamp-a.png", 810000L + (stamp % 10000), MediaKind.PHOTO, "Pictures/E2E", "E2E", 64, 48, 0, "image/png", "png", root)
        val photo2 = E2ETestSupport.stage("photo64.jpg", "e2e-$stamp-b.jpg", 820000L + (stamp % 10000), MediaKind.PHOTO, "Pictures/E2E", "E2E", 64, 48, 0, "image/jpeg", "jpg", root)
        val outputs = mutableListOf<String?>()
        val verifyFiles = mutableListOf<File>()
        val plan = ConversionPlan(
            entries = listOf(photo1.entry, photo2.entry),
            photo = PhotoConfig(codec = PhotoCodec.JXL, quality = 80, effort = 4),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
        try {
            E2ETestSupport.startPlan(ctx, plan)
            var maxPercent = 0
            var sawRunning = false
            var sawProgressState = false
            E2ETestSupport.waitUntil(60_000, "фото-задание не завершилось") {
                val s = E2ETestSupport.snapshot()
                maxPercent = maxOf(maxPercent, s.overallPercent)
                assertTrue("overallPercent=${s.overallPercent} > 100", s.overallPercent <= 100)
                if (s.running) sawRunning = true
                if (s.running && s.items.any { it.state == "running" || it.state == "pending" }) sawProgressState = true
                s.finished && !s.running
            }
            val final = E2ETestSupport.waitFinished(ctx, 20_000)
            assertTrue("не увидели running у сервиса: ${E2ETestSupport.describe(final)}", sawRunning || sawProgressState)
            assertTrue(maxPercent in 0..100)
            assertEquals("ожидались 2 успешных фото: ${E2ETestSupport.describe(final)}", 2, final.succeeded)
            assertEquals(0, final.failed)
            assertEquals(0, final.cancelled)
            assertEquals(100, final.overallPercent)
            assertTrue(final.message.contains(AppText.str(R.string.l10n_0038).substringBefore("%")))
            assertEquals(photo1.entry.sizeBytes + photo2.entry.sizeBytes, final.beforeBytes)
            assertTrue(final.savedBytes >= 0)
            assertEquals(2, final.items.size)
            final.items.forEachIndexed { index, item ->
                assertEquals("item=${item}", "succeeded", item.state)
                assertEquals(100, item.percent)
                val uri = item.outputUri
                assertNotNull("нет outputUri у ${item.entry.name}", uri)
                assertTrue("outputUri=$uri", uri!!.startsWith("content://"))
                assertTrue("outputBytes=${item.outputBytes}", item.outputBytes > 0)
                outputs += uri
                val target = File(E2ETestSupport.stagingRoot(), "decoded-$index.jxl")
                val png = File(E2ETestSupport.stagingRoot(), "decoded-$index.png")
                verifyFiles += target
                verifyFiles += png
                E2ETestSupport.copyUriToFile(ctx, uri, target)
                assertTrue("JXL-файл пуст", target.length() > 0)
                // G5.3: probe_features классифицирует JXL (format=jxl, decodable=true).
                val jxlProbe = E2ETestSupport.probePhoto(target).getJSONObject("probe")
                assertEquals("jxl", jxlProbe.getString("format"))
                assertTrue("JXL probe должен быть decodable: $jxlProbe", jxlProbe.getBoolean("decodable"))
                // Реальное декодирование результата: Android FFmpeg/libjxl читает JXL → PNG.
                val request = JSONObject()
                    .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
                    .put("input_path", target.absolutePath)
                    .put("output_path", png.absolutePath)
                    .put("settings", CoreBridge.photoSettingsJson(PhotoConfig(codec = PhotoCodec.PNG, lossless = true)))
                    .put("threads", 1)
                val decodeResult = JSONObject(convertPhoto(request.toString()))
                assertTrue(decodeResult.getLong("bytes") > 0)
                val probe = E2ETestSupport.probePhoto(png)
                assertEquals("png", probe.getJSONObject("probe").getString("format"))
                assertTrue("декодированный PNG не читается: $probe", probe.getJSONObject("probe").getBoolean("decodable"))
                val header = png.readBytes()
                assertTrue("PNG signature", header.size > 24 && header[0] == 0x89.toByte() && header[1] == 'P'.code.toByte())
                fun beInt(offset: Int): Int = ((header[offset].toInt() and 0xFF) shl 24) or
                    ((header[offset + 1].toInt() and 0xFF) shl 16) or
                    ((header[offset + 2].toInt() and 0xFF) shl 8) or
                    (header[offset + 3].toInt() and 0xFF)
                assertEquals(64, beInt(16))
                assertEquals(48, beInt(20))
            }
            // staging не должен остаться после завершения.
            val leftovers = File(ctx.cacheDir, "jobs").walkTopDown().filter { it.name.contains(".shrink-part") }.toList()
            assertTrue("staging leftovers: $leftovers", leftovers.isEmpty())
            // Room-история задания: status completed, 2 успешных, прогноз заполнен.
            val record = E2ETestSupport.recordHistory(ctx) { r ->
                r.items.any { it.name == photo1.entry.name } && r.items.size == 2
            }
            assertNotNull("запись истории не найдена", record)
            assertEquals("completed", record!!.status)
            assertEquals(2, record.succeeded)
            assertEquals(2, record.totalItems)
            assertNotNull("прогноз должен быть сохранён", record.predictedExpectedBytes)
            assertTrue(record.items.all { it.outputUri != null && it.outputBytes > 0 })
            assertFalse(record.jobId.isBlank())
        } finally {
            verifyFiles.forEach { it.parentFile?.deleteRecursively() }
            E2ETestSupport.cleanup(listOf(photo1, photo2), outputs, scenario)
        }
    }
}
