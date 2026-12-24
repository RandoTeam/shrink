package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.data.output.OutputLayoutPlanner
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** E2E раскладки/публикации (шаг 49): MirrorSource в MediaStore + Flat/ByMediaType/CustomRules в Rust. */
@RunWith(AndroidJUnit4::class)
class MirroredLayoutE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun servicePublishesMirroredSubfoldersInMediaStore() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        val stamp = System.nanoTime() % 1_000_000
        val root = E2ETestSupport.stagingRoot()
        val camera = E2ETestSupport.stage("photo64.png", "mirror-$stamp-cam.png", 840001L + (stamp % 1000), MediaKind.PHOTO, "Pictures/Camera", "Camera", 64, 48, 0, "image/png", "png", root)
        val downloads = E2ETestSupport.stage("photo64.jpg", "mirror-$stamp-dl.jpg", 840002L + (stamp % 1000), MediaKind.PHOTO, "Pictures/Downloads", "Downloads", 64, 48, 0, "image/jpeg", "jpg", root)
        val outputs = mutableListOf<String?>()
        val plan = ConversionPlan(
            entries = listOf(camera.entry, downloads.entry),
            photo = PhotoConfig(codec = PhotoCodec.WEBP, quality = 80, effort = 4),
            video = VideoConfig(),
            settings = AppSettings(layoutMode = OutputLayoutMode.MIRROR),
            featurePolicies = emptyMap(),
        )
        try {
            E2ETestSupport.startPlan(ctx, plan)
            val final = E2ETestSupport.waitFinished(ctx, 60_000)
            assertEquals(E2ETestSupport.describe(final), 2, final.succeeded)
            final.items.forEach { item ->
                assertNotNull(item.outputUri)
                outputs += item.outputUri
            }
            val first = final.items.first { it.entry.id == camera.entry.id }
            val second = final.items.first { it.entry.id == downloads.entry.id }
            val rel1 = E2ETestSupport.mediaStoreRelativePath(ctx, first.outputUri!!)
            val rel2 = E2ETestSupport.mediaStoreRelativePath(ctx, second.outputUri!!)
            assertNotNull(rel1)
            assertNotNull(rel2)
            assertTrue("Camera должен быть в Pictures/Shrink/Camera/: $rel1", rel1!!.contains("Pictures/Shrink/Camera/"))
            assertTrue("Downloads должен быть в Pictures/Shrink/Downloads/: $rel2", rel2!!.contains("Pictures/Shrink/Downloads/"))
            assertTrue(E2ETestSupport.mediaStoreDisplayName(ctx, first.outputUri)!!.endsWith(".webp"))
        } finally {
            E2ETestSupport.cleanup(listOf(camera, downloads), outputs, scenario)
        }
    }

    @Test
    fun rustLayoutModesAndCustomRulePriorityAreReal() {
        val stamp = System.nanoTime() % 1_000_000
        val photo = E2ETestSupport.stage("photo64.png", "layout-$stamp.png", 841001L, MediaKind.PHOTO, "Pictures/Trips/2026", "2026", 64, 48, 0, "image/png", "png")
        val video = E2ETestSupport.stage("tiny-video.mp4", "layout-$stamp.mp4", 841002L, MediaKind.VIDEO, "Movies/Trips", "Trips", 32, 24, 600, "video/mp4", "mp4")
        val entries = listOf(photo.entry, video.entry)
        try {
            val flat = CoreBridge.layoutPlan(entries, PhotoConfig(codec = PhotoCodec.WEBP), VideoConfig(), OutputLayoutMode.FLAT)
            assertEquals(null, flat.error)
            assertTrue(flat.entries.all { it.targetFolder.isEmpty() })
            val byType = CoreBridge.layoutPlan(entries, PhotoConfig(codec = PhotoCodec.AVIF), VideoConfig(), OutputLayoutMode.BY_TYPE, "Photos", "Videos")
            assertEquals(null, byType.error)
            assertEquals("Photos", byType.entries.first { it.mediaId == photo.entry.id.toString() }.targetFolder)
            assertEquals("Videos", byType.entries.first { it.mediaId == video.entry.id.toString() }.targetFolder)
            val rules = listOf(
                LayoutRuleConfig(LayoutRuleMatch.MEDIA_TYPE, "photo", "FallbackPhotos"),
                LayoutRuleConfig(LayoutRuleMatch.FOLDER, "Pictures/Trips", "TripPhotos"),
                LayoutRuleConfig(LayoutRuleMatch.FILE, photo.entry.id.toString(), "FileSpecial"),
            )
            val custom = CoreBridge.layoutPlan(entries, PhotoConfig(codec = PhotoCodec.WEBP), VideoConfig(), OutputLayoutMode.CUSTOM, rules = rules)
            assertEquals(null, custom.error)
            assertEquals("FileSpecial", custom.entries.first { it.mediaId == photo.entry.id.toString() }.targetFolder)
            // Видео не попало под файловое/папочное правила и возвращается к зеркалированию (bucket Trips).
            assertEquals("Trips", custom.entries.first { it.mediaId == video.entry.id.toString() }.targetFolder)
            val typeOnly = CoreBridge.layoutPlan(entries, PhotoConfig(codec = PhotoCodec.WEBP), VideoConfig(), OutputLayoutMode.CUSTOM, rules = listOf(LayoutRuleConfig(LayoutRuleMatch.MEDIA_TYPE, "video", "VideoType")))
            assertEquals(null, typeOnly.error)
            assertEquals("VideoType", typeOnly.entries.first { it.mediaId == video.entry.id.toString() }.targetFolder)
            assertEquals("2026", typeOnly.entries.first { it.mediaId == photo.entry.id.toString() }.targetFolder)
            // unique_relative_path учитывает existing_paths.
            val unique = CoreBridge.layoutPlan(listOf(photo.entry), PhotoConfig(codec = PhotoCodec.WEBP), VideoConfig(), OutputLayoutMode.FLAT, existingPaths = listOf(custom.entries.first().fileName))
            assertEquals(null, unique.error)
            assertTrue(unique.entries.single().fileName != custom.entries.first().fileName)
            assertTrue(unique.entries.single().fileName.contains("(1)"))
            val plan = OutputLayoutPlanner.plan(ctx, entries, PhotoConfig(codec = PhotoCodec.WEBP), VideoConfig(), AppSettings(layoutMode = OutputLayoutMode.MIRROR))
            assertEquals(null, plan.error)
            assertTrue(plan.folders.isNotEmpty())
            val json = JSONObject().put("ok", true)
            assertTrue(json.getBoolean("ok"))
        } finally {
            E2ETestSupport.cleanup(listOf(photo, video), emptyList(), null)
        }
    }
}
