package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.core.FfiException
import dev.randoteam.shrink.core.convertPhoto
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * E2E дополнений фото на эмуляторе (шаги 40/49): реальный `convert_photo` с
 * линкованными libultrahdr/FFmpeg для метаданных, Motion Photo и Ultra HDR;
 * типизированные FeatureBlocked/Unsupported/HEIC, post-probe результата.
 */
@RunWith(AndroidJUnit4::class)
class PhotoFeaturesE2ETest {
    private val ctx = E2ETestSupport.context()

    private fun convert(
        source: File,
        output: File,
        cfg: PhotoConfig,
        policies: Map<String, FeaturePolicy> = emptyMap(),
    ): JSONObject {
        val request = JSONObject()
            .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
            .put("input_path", source.absolutePath)
            .put("output_path", output.absolutePath)
            .put("settings", CoreBridge.photoSettingsJson(cfg, policies))
            .put("threads", 2)
        return JSONObject(convertPhoto(request.toString()))
    }

    private fun probe(file: File): JSONObject = E2ETestSupport.probePhoto(file)

    private fun featureList(probe: JSONObject): List<String> {
        val arr = probe.getJSONArray("features")
        return (0 until arr.length()).map { arr.getString(it) }
    }

    private fun expectCode(code: String, block: () -> Unit) {
        var failure: FfiException.Failure? = null
        try {
            block()
        } catch (e: FfiException.Failure) {
            failure = e
        }
        assertNotNull("ожидалась типизированная ошибка $code", failure)
        assertEquals(failure!!.code, code)
    }

    private fun copyAsset(assetName: String, name: String): File {
        val dir = E2ETestSupport.stagingRoot()
        val file = File(dir, name)
        file.writeBytes(E2ETestSupport.asset(assetName))
        return file
    }

    @Test
    fun jpegMetadataPreservedAndGpsRemovedByPlan() {
        val source = copyAsset("metadata-source.jpg", "metadata-source.jpg")
        val preserved = File(source.parentFile, "preserved.jpg")
        val stripped = File(source.parentFile, "stripped.jpg")
        try {
            val srcProbe = probe(source)
            val features = featureList(srcProbe)
            assertTrue("исходник без ICC/EXIF/GPS: $features", features.containsAll(listOf("icc_profile", "exif_xmp", "gps_location")))
            val result = convert(source, preserved, PhotoConfig(codec = PhotoCodec.JPEG, quality = 85))
            assertTrue(result.getLong("bytes") > 0)
            assertEquals("jpeg", result.getString("codec"))
            val outFeatures = featureList(probe(preserved))
            assertTrue("JPEG→JPEG потерял ICC/EXIF/GPS: $outFeatures", outFeatures.containsAll(listOf("icc_profile", "exif_xmp", "gps_location")))

            // Явное удаление GPS-политикой сохраняет EXIF/XMP/ICC (тег 0x8825 вырезан).
            val gpsRemoved = convert(source, stripped, PhotoConfig(codec = PhotoCodec.JPEG, quality = 85), mapOf("gps_location" to FeaturePolicy.REMOVE))
            assertTrue(gpsRemoved.getLong("bytes") > 0)
            val gpsFeatures = featureList(probe(stripped))
            assertFalse("GPS должен быть удалён: $gpsFeatures", gpsFeatures.contains("gps_location"))
            assertTrue("EXIF/ICC должны остаться: $gpsFeatures", gpsFeatures.contains("exif_xmp"))
        } finally {
            source.parentFile?.deleteRecursively()
        }
    }

    @Test
    fun motionPhotoJpegPreserveAndWebpBlockedOrRemoved() {
        val source = copyAsset("motion-source.jpg", "motion-source.jpg")
        val jpegOut = File(source.parentFile, "motion-out.jpg")
        val webpBlocked = File(source.parentFile, "motion-blocked.webp")
        val webpRemoved = File(source.parentFile, "motion-removed.webp")
        try {
            val srcFeatures = featureList(probe(source))
            assertTrue("Motion Photo не распознан: $srcFeatures", srcFeatures.contains("motion_photo"))
            val ok = convert(source, jpegOut, PhotoConfig(codec = PhotoCodec.JPEG, quality = 85))
            assertTrue(ok.getLong("bytes") > 0)
            val outFeatures = featureList(probe(jpegOut))
            assertTrue("Motion Photo потерян JPEG→JPEG: $outFeatures", outFeatures.contains("motion_photo"))
            assertTrue(outFeatures.contains("exif_xmp"))

            expectCode("invalid_settings") {
                convert(source, webpBlocked, PhotoConfig(codec = PhotoCodec.WEBP, quality = 80))
            }
            assertFalse("заблокированный выход не должен существовать", webpBlocked.exists())

            convert(source, webpRemoved, PhotoConfig(codec = PhotoCodec.WEBP, quality = 80, stripMetadata = true), mapOf("motion_photo" to FeaturePolicy.REMOVE))
            assertTrue(webpRemoved.isFile && webpRemoved.length() > 0)
            val removedFeatures = featureList(probe(webpRemoved))
            assertFalse("Motion Photo должен быть удалён: $removedFeatures", removedFeatures.contains("motion_photo"))
            assertFalse("XMP должен быть удалён strip_metadata: $removedFeatures", removedFeatures.contains("exif_xmp"))
        } finally {
            source.parentFile?.deleteRecursively()
        }
    }

    @Test
    fun ultraHdrJpegReencodeAvifUnsupportedAndPlainRemoval() {
        val source = copyAsset("ultra-source.jpg", "ultra-source.jpg")
        val jpegOut = File(source.parentFile, "ultra-out.jpg")
        val avifOut = File(source.parentFile, "ultra-out.avif")
        val plainOut = File(source.parentFile, "ultra-plain.jpg")
        try {
            val src = probe(source)
            assertTrue("Ultra HDR не распознан: ${featureList(src)}", featureList(src).contains("ultra_hdr_gainmap"))
            assertTrue("libultrahdr не подтвердил Ultra HDR источника", src.getJSONObject("probe").getBoolean("ultra_hdr"))

            val ok = convert(source, jpegOut, PhotoConfig(codec = PhotoCodec.JPEG, quality = 80))
            assertTrue(ok.getLong("bytes") > 0)
            val outProbe = probe(jpegOut)
            assertTrue("Ultra HDR потерян: ${featureList(outProbe)}", featureList(outProbe).contains("ultra_hdr_gainmap"))
            assertTrue("libultrahdr не подтвердил Ultra HDR результата: $outProbe", outProbe.getJSONObject("probe").getBoolean("ultra_hdr"))

            // G5.3: gain map → AVIF теперь Incompatible в матрице, Preserve блокируется планом
            // до запуска (invalid_settings), а не доходит до защитного Unsupported.
            expectCode("invalid_settings") {
                convert(source, avifOut, PhotoConfig(codec = PhotoCodec.AVIF, quality = 80))
            }
            assertFalse(avifOut.exists())

            // Противоречие: strip_metadata при сохранении gain map → Unsupported.
            expectCode("unsupported") {
                convert(source, File(source.parentFile, "conflict.jpg"), PhotoConfig(codec = PhotoCodec.JPEG, quality = 80, stripMetadata = true))
            }

            convert(source, plainOut, PhotoConfig(codec = PhotoCodec.JPEG, quality = 80, stripMetadata = true), mapOf("ultra_hdr_gainmap" to FeaturePolicy.REMOVE))
            val plainProbe = probe(plainOut)
            assertFalse("Ultra HDR должен быть удалён: ${featureList(plainProbe)}", featureList(plainProbe).contains("ultra_hdr_gainmap"))
            assertFalse(plainProbe.getJSONObject("probe").getBoolean("ultra_hdr"))
        } finally {
            source.parentFile?.deleteRecursively()
        }
    }

    @Test
    fun heicEncodeIsTypedUnsupportedOnAndroid() {
        val source = copyAsset("photo64.png", "heic-in.png")
        val out = File(source.parentFile, "heic-out.heic")
        try {
            val request = JSONObject()
                .put("ffmpeg_path", Engine.ffmpeg(ctx).absolutePath)
                .put("input_path", source.absolutePath)
                .put("output_path", out.absolutePath)
                .put("settings", JSONObject().put("codec", "heic"))
                .put("threads", 1)
            var failure: FfiException.Failure? = null
            try {
                convertPhoto(request.toString())
            } catch (e: FfiException.Failure) {
                failure = e
            }
            assertNotNull("HEIC должен вернуть typed Unsupported", failure)
            assertEquals("unsupported", failure!!.code)
            assertFalse("HEIC-файл не должен создаваться", out.exists())
        } finally {
            source.parentFile?.deleteRecursively()
        }
    }

    @Test
    fun animatedGifAndPngAlphaPreserveBlockedAndRemovePaths() {
        val gif = copyAsset("anim.gif", "anim.gif")
        val alpha = copyAsset("alpha.png", "alpha.png")
        val gifWebp = File(gif.parentFile, "anim-out.webp")
        val gifJxl = File(gif.parentFile, "anim-out.jxl")
        val alphaWebp = File(alpha.parentFile, "alpha-out.webp")
        val alphaJpegBlocked = File(alpha.parentFile, "alpha-blocked.jpg")
        val alphaJpegRemoved = File(alpha.parentFile, "alpha-removed.jpg")
        try {
            val gifFeatures = featureList(probe(gif))
            assertTrue("GIF-анимация не распознана: $gifFeatures", gifFeatures.contains("animated_image"))
            convert(gif, gifWebp, PhotoConfig(codec = PhotoCodec.WEBP, quality = 80))
            val webpFeatures = featureList(probe(gifWebp))
            assertTrue("GIF→WebP потерял анимацию: $webpFeatures", webpFeatures.contains("animated_image"))

            // G5.3: анимированный JXL теперь Incompatible в матрице → блокировка планом.
            expectCode("invalid_settings") {
                convert(gif, gifJxl, PhotoConfig(codec = PhotoCodec.JXL, quality = 80))
            }
            assertFalse("заблокированный JXL не должен существовать", gifJxl.exists())

            val alphaFeatures = featureList(probe(alpha))
            assertTrue("PNG-альфа не распознана: $alphaFeatures", alphaFeatures.contains("alpha_channel"))
            convert(alpha, alphaWebp, PhotoConfig(codec = PhotoCodec.WEBP, lossless = true))
            val alphaOut = probe(alphaWebp)
            assertTrue("PNG→WebP потерял альфу: ${featureList(alphaOut)}", featureList(alphaOut).contains("alpha_channel"))
            // WebP-байтовый детектор подтверждает альфу; libheif-probe поле alpha применимо только к HEIF.
            assertTrue("WebP-probe: ${alphaOut.getJSONObject("probe")}", alphaOut.getJSONObject("probe").isNull("alpha") || alphaOut.getJSONObject("probe").getBoolean("alpha"))

            expectCode("invalid_settings") {
                convert(alpha, alphaJpegBlocked, PhotoConfig(codec = PhotoCodec.JPEG, quality = 85))
            }
            assertFalse(alphaJpegBlocked.exists())
            convert(
                alpha, alphaJpegRemoved, PhotoConfig(codec = PhotoCodec.JPEG, quality = 85),
                mapOf("alpha_channel" to FeaturePolicy.REMOVE),
            )
            assertTrue(alphaJpegRemoved.isFile && alphaJpegRemoved.length() > 0)
            assertFalse(featureList(probe(alphaJpegRemoved)).contains("alpha_channel"))
        } finally {
            gif.parentFile?.deleteRecursively()
            alpha.parentFile?.deleteRecursively()
        }
    }
}
