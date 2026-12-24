package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.cleanup.CleanupCompanionRef
import dev.randoteam.shrink.data.cleanup.CleanupOutcome
import dev.randoteam.shrink.data.cleanup.CleanupScope
import dev.randoteam.shrink.data.cleanup.CleanupSelection
import dev.randoteam.shrink.data.cleanup.CleanupTarget
import dev.randoteam.shrink.data.cleanup.DeleteRequestFlow
import dev.randoteam.shrink.data.cleanup.LivePhotoCompanions
import dev.randoteam.shrink.data.cleanup.MediaStoreTrash
import dev.randoteam.shrink.data.cleanup.SourceCleanup
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class SourceCleanupTest {
    private val ctx: Context = ApplicationProvider.getApplicationContext()
    private val stamp = System.nanoTime()

    private fun entry(
        id: Long,
        kind: MediaKind,
        name: String,
        folder: String = "Pictures/Camera",
        uri: Uri = Uri.parse("content://media/external/images/media/$id"),
        companions: List<String> = emptyList(),
    ) = MediaEntry(
        id = id,
        uri = uri,
        kind = kind,
        name = name,
        folder = folder,
        bucket = folder.substringAfterLast('/'),
        dateMs = 1700000000000L + id,
        sizeBytes = 4_000_000,
        width = 100,
        height = 100,
        durationMs = 0,
        mime = if (kind == MediaKind.PHOTO) "image/jpeg" else "video/mp4",
        format = name.substringAfterLast('.', "jpg"),
        companionUris = companions,
    )

    private fun snapshot(items: List<ItemSnapshot>, finished: Boolean = true, running: Boolean = false) = ConversionSnapshot(
        running = running,
        finished = finished,
        overallPercent = if (finished) 100 else 45,
        items = items,
        beforeBytes = items.sumOf { it.entry.sizeBytes },
        succeeded = items.count { it.state == "succeeded" },
        failed = items.count { it.state == "failed" },
        message = if (finished) "Готово" else "Выполняется",
    )

    @Test
    fun onlyConfirmedSucceededWithResultAndExistingSourceAreEligible() {
        val ok = entry(1, MediaKind.PHOTO, "ok.jpg", folder = "Pictures/Camera")
        val failed = entry(2, MediaKind.PHOTO, "failed.jpg")
        val noOutput = entry(3, MediaKind.PHOTO, "noout.jpg")
        val deletedSource = entry(4, MediaKind.PHOTO, "gone.jpg")
        val snap = snapshot(
            listOf(
                ItemSnapshot(ok, "succeeded", 100, null, "content://media/external/images/media/11", 1_100_000),
                ItemSnapshot(failed, "failed", 30, "verification: fail", "content://media/external/images/media/12", 0),
                ItemSnapshot(noOutput, "succeeded", 100, null, null, 0),
                ItemSnapshot(deletedSource, "succeeded", 100, null, "content://media/external/images/media/13", 900_000),
            ),
        )
        val plan = SourceCleanup.buildPlan(
            snap,
            allMedia = listOf(ok, failed, noOutput, deletedSource),
            selection = CleanupSelection(),
            outputExists = { it != "content://media/external/images/media/missing" },
            sourceExists = { it.id != 4L },
        )
        assertEquals(listOf(1L), plan.eligible.map { it.entry.id })
        assertEquals(3, plan.skipped.size)
        val reasons = plan.skipped.joinToString(" | ") { "${it.entry.id}:${it.reason}" }
        assertTrue(reasons.contains("2:") && reasons.contains("10") || reasons.contains("2:"))
        assertTrue(reasons.contains("3:"))
        assertTrue(reasons.contains("4:") && reasons.contains("отсутствует"))
        // Невалидный outputExists / неоконченное задание.
        val badOutput = SourceCleanup.buildPlan(snap, listOf(ok), CleanupSelection(), outputExists = { false }, sourceExists = { true })
        assertTrue(badOutput.eligible.isEmpty())
        assertTrue(badOutput.skipped.any { it.reason.contains("недоступен для проверки") })
        val running = SourceCleanup.buildPlan(snapshot(listOf(ItemSnapshot(ok, "succeeded", 100, null, "content://media/external/images/media/1", 100)), finished = false, running = true), listOf(ok), CleanupSelection())
        assertTrue(running.eligible.isEmpty())
        assertTrue(running.skipped.all { it.reason.contains("не завершено") })
    }

    @Test
    fun livePhotoCompanionsNeedExplicitConsentAndHeuristicFindsMov() {
        val photo = entry(10, MediaKind.PHOTO, "IMG_001.jpg", folder = "Pictures/Camera")
        val companion = entry(11, MediaKind.VIDEO, "IMG_001.MOV", folder = "Pictures/Camera", uri = Uri.parse("content://media/external/video/media/11"))
        val other = entry(12, MediaKind.VIDEO, "IMG_002.MOV", folder = "Pictures/Camera", uri = Uri.parse("content://media/external/video/media/12"))
        val all = listOf(photo, companion, other)
        val found = LivePhotoCompanions.find(photo, all)
        assertEquals(listOf(11L), found.map { it.id })
        assertTrue(LivePhotoCompanions.hasCompanions(photo, all))
        assertFalse(LivePhotoCompanions.hasCompanions(other, all))
        // Явный companionUris без записи в allMedia отражается в unresolved именах.
        val explicit = photo.copy(companionUris = listOf("content://media/external/video/media/99"))
        assertEquals(listOf("99"), LivePhotoCompanions.unresolvedUriNames(explicit, emptyList()))

        val snap = snapshot(listOf(ItemSnapshot(photo, "succeeded", 100, null, "content://media/external/images/media/101", 1_000_000)))
        val skipped = SourceCleanup.buildPlan(snap, all, CleanupSelection(), outputExists = { true }, sourceExists = { true })
        assertTrue(skipped.eligible.isEmpty())
        assertTrue(skipped.skipped.single().reason.contains("Live Photo"))
        val allowed = SourceCleanup.buildPlan(snap, all, CleanupSelection(includeLiveCompanions = true), outputExists = { true }, sourceExists = { true })
        val candidate = allowed.eligible.single()
        assertEquals(listOf("IMG_001.MOV"), candidate.companions.map { it.name })
        assertEquals(1, allowed.companionCount)
        val targets = SourceCleanup.targetsOf(allowed)
        assertEquals(2, targets.size)
        assertTrue(targets.any { it.isCompanion && it.label == "IMG_001.MOV" })
        assertTrue(allowed.summary.contains("1 исходник") && allowed.summary.contains("1 компаньон"))
    }

    @Test
    fun scopeFiltersAndSplitTargetsBehave() {
        val photo = entry(20, MediaKind.PHOTO, "p.jpg", folder = "Pictures/Camera")
        val video = entry(21, MediaKind.VIDEO, "v.mp4", folder = "Movies/Trips", uri = Uri.parse("content://media/external/video/media/21"))
        val snap = snapshot(
            listOf(
                ItemSnapshot(photo, "succeeded", 100, null, "content://media/external/images/media/201", 1000),
                ItemSnapshot(video, "succeeded", 100, null, "content://media/external/video/media/202", 2000),
            ),
        )
        val photos = SourceCleanup.buildPlan(snap, listOf(photo, video), CleanupSelection(scope = CleanupScope.PHOTOS), outputExists = { true }, sourceExists = { true })
        assertEquals(listOf(20L), photos.eligible.map { it.entry.id })
        val videos = SourceCleanup.buildPlan(snap, listOf(photo, video), CleanupSelection(scope = CleanupScope.VIDEOS), outputExists = { true }, sourceExists = { true })
        assertEquals(listOf(21L), videos.eligible.map { it.entry.id })
        val byFolder = SourceCleanup.buildPlan(snap, listOf(photo, video), CleanupSelection(scope = CleanupScope.FOLDERS, folders = setOf("Movies/Trips")), outputExists = { true }, sourceExists = { true })
        assertEquals(listOf(21L), byFolder.eligible.map { it.entry.id })
        assertEquals(listOf("Movies/Trips", "Pictures/Camera"), SourceCleanup.foldersOf(byFolder.copy(eligible = videos.eligible + photos.eligible)))
        val targets = SourceCleanup.targetsOf(byFolder)
        val split = DeleteRequestFlow.split(targets + CleanupTarget("file", "file:///tmp/x", 99, false, "photo"))
        assertEquals(1, split.mediaStore.size)
        assertEquals(1, split.direct.size)
        assertTrue(MediaStoreTrash.isMediaStore(Uri.parse("content://media/external/images/media/1")))
        assertFalse(MediaStoreTrash.isMediaStore(Uri.parse("file:///tmp/x")))
    }

    @Test
    fun directDeletionRemovesFilesAndReportsFailuresHonestly() {
        val dir = File(ctx.cacheDir, "cleanup-test-$stamp").apply { mkdirs() }
        val source = File(dir, "source.jpg").apply { writeText("src") }
        val companion = File(dir, "source.MOV").apply { writeText("mov") }
        val output = File(dir, "out.webp").apply { writeText("out") }
        val nonEmptyDir = File(dir, "not-a-file").apply { mkdirs() }
        File(nonEmptyDir, "child").writeText("x")
        try {
            val targets = listOf(
                CleanupTarget("source.jpg", Uri.fromFile(source).toString(), 1L, false, "photo"),
                CleanupTarget("source.MOV", Uri.fromFile(companion).toString(), 2L, true, "video"),
                CleanupTarget("not-a-file", Uri.fromFile(nonEmptyDir).toString(), 3L, false, "photo"),
                CleanupTarget("bad scheme", "weird://x/y", 4L, false, "photo"),
            )
            val result = DeleteRequestFlow.deleteDirect(ctx, targets)
            assertEquals(setOf(1L), result.deletedSourceIds)
            assertEquals(1, result.deletedCompanionCount)
            assertEquals(2, result.failedLabels.size)
            assertTrue(result.failedLabels.any { it.contains("not-a-file") })
            assertTrue(result.failedLabels.any { it.contains("неподдерживаемая") })
            assertFalse(source.exists())
            assertFalse(companion.exists())
            assertTrue("результат конвертации не должен удаляться", output.exists())
            assertFalse(DeleteRequestFlow.sourceExists(ctx, entry(1, MediaKind.PHOTO, "source.jpg", uri = Uri.fromFile(source))))
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun outcomeSummaryNeverClaimsDeletedOnRejectOrFailureOnly() {
        val rejected = CleanupOutcome(rejected = true, failedLabels = listOf("a.jpg: системный запрос отклонён"))
        assertFalse(rejected.deletedAny)
        assertTrue(rejected.summary.contains("отменено пользователем"))
        val none = CleanupOutcome(failedLabels = listOf("a.jpg: нет прав"))
        assertFalse(none.deletedAny)
        assertTrue(none.summary.contains("Удалено исходников: 0"))
        assertTrue(none.summary.contains("не удалено: 1"))
        val partial = CleanupOutcome(deletedSourceIds = setOf(1L), deletedCompanionCount = 1, failedLabels = listOf("b.jpg: fail"), skippedReasons = listOf("c: skip"))
        assertTrue(partial.deletedAny)
        assertTrue(partial.summary.contains("Удалено исходников: 1"))
        assertTrue(partial.summary.contains("компаньонов: 1"))
        assertTrue(partial.summary.contains("пропущено: 1"))
    }
}
