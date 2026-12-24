package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E сохранения дополнений через сервис (шаги 40/49): метаданные ICC/EXIF/GPS + Motion Photo JPEG→JPEG. */
@RunWith(AndroidJUnit4::class)
class FeaturePreservationE2ETest {
    private val ctx = E2ETestSupport.context()

    private fun features(probe: org.json.JSONObject): List<String> {
        val arr = probe.getJSONArray("features")
        return (0 until arr.length()).map { arr.getString(it) }
    }

    @Test
    fun servicePreservesMetadataAndMotionPhotoInJpegOutputs() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val root = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val metadata = E2ETestSupport.stage("metadata-source.jpg", "preserve-$stamp-meta.jpg", 890001L + (stamp % 1000), MediaKind.PHOTO, "Pictures/Preserve", "Preserve", 64, 48, 0, "image/jpeg", "jpg", root)
        val motion = E2ETestSupport.stage("motion-source.jpg", "preserve-$stamp-motion.jpg", 890002L + (stamp % 1000), MediaKind.PHOTO, "Pictures/Preserve", "Preserve", 64, 48, 0, "image/jpeg", "jpg", root)
        val outputs = mutableListOf<String?>()
        val verifyFiles = mutableListOf<File>()
        val plan = ConversionPlan(
            entries = listOf(metadata.entry, motion.entry),
            photo = PhotoConfig(codec = PhotoCodec.JPEG, quality = 86),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 2, smartPhoto = false, thermal = ThermalConfig()),
            featurePolicies = emptyMap(), // Preserve по умолчанию
        )
        try {
            E2ETestSupport.startPlan(ctx, plan)
            val final = E2ETestSupport.waitFinished(ctx, 90_000)
            assertEquals(E2ETestSupport.describe(final), 2, final.succeeded)
            assertEquals(0, final.failed)
            final.items.forEach { item ->
                assertNotNull(item.outputUri)
                outputs += item.outputUri
            }
            val metaItem = final.items.first { it.entry.id == metadata.entry.id }
            val motionItem = final.items.first { it.entry.id == motion.entry.id }
            val metaFile = E2ETestSupport.copyUriToFile(ctx, metaItem.outputUri!!, File(E2ETestSupport.stagingRoot(), "preserve-meta.jpg"))
            val motionFile = E2ETestSupport.copyUriToFile(ctx, motionItem.outputUri!!, File(E2ETestSupport.stagingRoot(), "preserve-motion.jpg"))
            verifyFiles += metaFile
            verifyFiles += motionFile
            val metaFeatures = features(E2ETestSupport.probePhoto(metaFile))
            assertTrue("ICC/EXIF/GPS должны сохраниться: $metaFeatures", metaFeatures.containsAll(listOf("icc_profile", "exif_xmp", "gps_location")))
            val motionFeatures = features(E2ETestSupport.probePhoto(motionFile))
            assertTrue("Motion Photo должен сохраниться: $motionFeatures", motionFeatures.contains("motion_photo"))
            assertTrue(motionFeatures.contains("exif_xmp"))
            assertTrue("размер motion выхода должен включать встроенное видео", motionFile.length() > 1500)
        } finally {
            verifyFiles.map { it.parentFile }.distinct().forEach { runCatching { it?.deleteRecursively() } }
            E2ETestSupport.cleanup(listOf(metadata, motion), outputs, scenario)
        }
    }
}
