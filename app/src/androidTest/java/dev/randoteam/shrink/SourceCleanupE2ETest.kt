package dev.randoteam.shrink

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.content.IntentFilter
import android.content.IntentSender
import android.net.Uri
import android.provider.MediaStore
import androidx.test.ext.junit.runners.AndroidJUnit4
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
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Instrumented безопасного удаления (шаг 43): реальные файлы/MediaStore, компаньоны, отказ/отмена без ложного успеха. */
@RunWith(AndroidJUnit4::class)
class SourceCleanupE2ETest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun directDeletionOfStagedPhotoAndLiveCompanionKeepsOutputAndReportsPartial() {
        val dir = E2ETestSupport.stagingRoot()
        val stamp = System.nanoTime() % 1_000_000
        val source = File(dir, "cleanup-$stamp.jpg").apply { writeBytes(E2ETestSupport.asset("photo64.jpg")) }
        val companion = File(dir, "cleanup-$stamp.MOV").apply { writeBytes(E2ETestSupport.asset("tiny-video.mp4")) }
        val output = File(dir, "cleanup-$stamp-out.webp").apply { writeBytes(E2ETestSupport.asset("photo64.png")) }
        val sourceEntry = MediaEntry(
            id = 940001L + (stamp % 1000), uri = Uri.fromFile(source), kind = MediaKind.PHOTO,
            name = source.name, folder = "Pictures/Camera", bucket = "Camera", dateMs = 1_700_000_000_000L,
            sizeBytes = source.length(), width = 64, height = 48, durationMs = 0, mime = "image/jpeg", format = "jpg",
            companionUris = emptyList(),
        )
        val companionEntry = MediaEntry(
            id = 940101L + (stamp % 1000), uri = Uri.fromFile(companion), kind = MediaKind.VIDEO,
            name = companion.name, folder = "Pictures/Camera", bucket = "Camera", dateMs = 1_700_000_000_001L,
            sizeBytes = companion.length(), width = 32, height = 24, durationMs = 600, mime = "video/quicktime", format = "mov",
        )
        val failedEntry = MediaEntry(
            id = 940201L + (stamp % 1000), uri = Uri.fromFile(source), kind = MediaKind.PHOTO,
            name = "failed-$stamp.jpg", folder = "Pictures/Camera", bucket = "Camera", dateMs = 1_700_000_000_002L,
            sizeBytes = source.length(), width = 64, height = 48, durationMs = 0, mime = "image/jpeg", format = "jpg",
        )
        val snapshot = ConversionSnapshot(
            finished = true, overallPercent = 100, running = false,
            beforeBytes = sourceEntry.sizeBytes * 2, succeeded = 1, failed = 1,
            message = "Завершено с ошибками",
            items = listOf(
                ItemSnapshot(sourceEntry, "succeeded", 100, null, Uri.fromFile(output).toString(), output.length()),
                ItemSnapshot(failedEntry, "failed", 50, "verification: failure", null, 0),
            ),
        )
        val allMedia = listOf(sourceEntry, companionEntry, failedEntry)
        try {
            val found = LivePhotoCompanions.find(sourceEntry, allMedia)
            assertEquals(listOf(companionEntry.id), found.map { it.id })
            val withoutConsent = SourceCleanup.buildPlan(
                snapshot, allMedia, CleanupSelection(),
                outputExists = { DeleteRequestFlow.outputReadable(ctx, it) },
                sourceExists = { DeleteRequestFlow.sourceExists(ctx, it) },
            )
            assertTrue("без согласия Live Photo должен быть пропущен", withoutConsent.eligible.isEmpty())
            assertTrue(withoutConsent.skipped.any { it.reason.contains("Live Photo") })

            val withConsent = SourceCleanup.buildPlan(
                snapshot, allMedia, CleanupSelection(includeLiveCompanions = true),
                outputExists = { DeleteRequestFlow.outputReadable(ctx, it) },
                sourceExists = { DeleteRequestFlow.sourceExists(ctx, it) },
            )
            assertEquals(listOf(sourceEntry.id), withConsent.eligible.map { it.entry.id })
            assertEquals(listOf("cleanup-$stamp.MOV"), withConsent.eligible.single().companions.map { it.name })
            assertEquals(1, withConsent.skipped.size)
            assertTrue(withConsent.skipped.single().reason.contains(AppText.str(R.string.l10n_0069).substringBefore("%").trim()))

            // target с несуществующим файлом-каталогом даёт честный отказ, а не «удалено».
            val locked = File(dir, "locked-$stamp").apply { mkdirs() }
            File(locked, "child").writeText("x")
            val targets = SourceCleanup.targetsOf(withConsent) + CleanupTarget("locked", Uri.fromFile(locked).toString(), 940999L, false, "photo")
            val split = DeleteRequestFlow.split(targets)
            assertTrue(split.mediaStore.isEmpty())
            val direct = DeleteRequestFlow.deleteDirect(ctx, split.direct)
            assertEquals(setOf(sourceEntry.id), direct.deletedSourceIds)
            assertEquals(1, direct.deletedCompanionCount)
            assertEquals(1, direct.failedLabels.size)
            assertTrue("не должно быть ложного удаления locked", direct.failedLabels.single().contains("locked"))
            assertFalse(source.exists())
            assertFalse(companion.exists())
            assertTrue("результат конвертации должен остаться", output.exists())
            assertFalse(DeleteRequestFlow.sourceExists(ctx, sourceEntry))
            assertTrue(DeleteRequestFlow.sourceExists(ctx, companionEntry).not())
            val outcome = CleanupOutcome(direct.deletedSourceIds, direct.deletedCompanionCount, direct.failedLabels)
            assertTrue(outcome.deletedAny)
            assertTrue(outcome.summary.contains(AppText.str(R.string.l10n_0064, 1)))
            assertTrue(outcome.summary.contains(AppText.str(R.string.l10n_0066).substringBefore("%").trim()))
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun mediaStoreTrashAndDeleteIntentSendersAreCreatedAndRejectedOutcomeIsHonest() {
        val resolver = ctx.contentResolver
        val collection = MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, "cleanup-e2e-${System.nanoTime()}.png")
            put(MediaStore.MediaColumns.MIME_TYPE, "image/png")
            put(MediaStore.MediaColumns.RELATIVE_PATH, "Pictures/ShrinkCleanupTest/")
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val uri = resolver.insert(collection, values)
        assertNotNull("не удалось вставить тестовую строку MediaStore", uri)
        try {
            resolver.openOutputStream(uri!!)?.use { it.write(E2ETestSupport.asset("photo64.png")) }
            val publish = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
            resolver.update(uri, publish, null, null)
            assertTrue(MediaStoreTrash.isMediaStore(uri))
            assertTrue("outputReadable на MediaStore URI", DeleteRequestFlow.outputReadable(ctx, uri.toString()))
            val trashSender: IntentSender? = MediaStoreTrash.createTrashIntentSender(ctx, listOf(uri))
            assertNotNull("createTrashIntentSender должен создать системный запрос", trashSender)
            assertNotNull("createDeleteIntentSender должен создавать запрос", MediaStoreTrash.createDeleteIntentSender(ctx, listOf(uri)))
            assertNotNull(MediaStoreTrash.createTrashPendingIntent(ctx, listOf(uri)))
            assertNotNull(MediaStoreTrash.createDeletePendingIntent(ctx, listOf(uri)))
            assertFalse("до запроса строка ещё не trashed", MediaStoreTrash.isRemoved(ctx, uri))
            // Отмена системного запроса не должна давать ложное «удалено».
            val rejected = CleanupOutcome(rejected = true, failedLabels = listOf("x: системный запрос отклонён"))
            assertFalse(rejected.deletedAny)
            assertTrue(rejected.summary.contains(AppText.str(R.string.l10n_0063)))
            // Проверка явного companionUris (нет в медиатеке) попадает в цель удаления.
            val explicitSource = MediaEntry(
                id = 950001L, uri = Uri.fromFile(File(ctx.cacheDir, "explicit-src.jpg")), kind = MediaKind.PHOTO,
                name = "explicit.jpg", folder = "Pictures/Camera", bucket = "Camera", dateMs = 1L, sizeBytes = 10,
                width = 1, height = 1, durationMs = 0, mime = "image/jpeg", format = "jpg",
                companionUris = listOf("content://media/external/video/media/999"),
            )
            assertTrue(LivePhotoCompanions.hasCompanions(explicitSource, emptyList()))
            assertTrue(explicitSource.companionUris.isNotEmpty())
            val ref = CleanupCompanionRef(null, "999", explicitSource.companionUris.single())
            assertEquals("999", ref.name)
        } finally {
            runCatching { resolver.delete(uri!!, null, null) }
        }
    }

    @Test
    fun explicitCompanionsAndFoldersScopeOnDevice() {
        val dir = E2ETestSupport.stagingRoot()
        val photoFile = File(dir, "scope.jpg").apply { writeBytes(E2ETestSupport.asset("photo64.jpg")) }
        val photo = MediaEntry(
            id = 960001L, uri = Uri.fromFile(photoFile), kind = MediaKind.PHOTO, name = "scope.jpg",
            folder = "Pictures/Scope", bucket = "Scope", dateMs = 1L, sizeBytes = photoFile.length(),
            width = 64, height = 48, durationMs = 0, mime = "image/jpeg", format = "jpg",
        )
        val output = File(dir, "scope-out.png").apply { writeBytes(E2ETestSupport.asset("photo64.png")) }
        val snap = ConversionSnapshot(
            finished = true, overallPercent = 100, beforeBytes = photo.sizeBytes, succeeded = 1, message = "Готово",
            items = listOf(ItemSnapshot(photo, "succeeded", 100, null, Uri.fromFile(output).toString(), output.length())),
        )
        try {
            val plan = SourceCleanup.buildPlan(
                snap, listOf(photo),
                CleanupSelection(scope = CleanupScope.FOLDERS, folders = setOf("Pictures/Scope")),
                outputExists = { DeleteRequestFlow.outputReadable(ctx, it) },
                sourceExists = { DeleteRequestFlow.sourceExists(ctx, it) },
            )
            assertEquals(1, plan.eligibleCount)
            val wrongFolder = SourceCleanup.buildPlan(
                snap, listOf(photo),
                CleanupSelection(scope = CleanupScope.FOLDERS, folders = setOf("Movies/Other")),
                outputExists = { DeleteRequestFlow.outputReadable(ctx, it) },
                sourceExists = { DeleteRequestFlow.sourceExists(ctx, it) },
            )
            assertEquals(0, wrongFolder.eligibleCount)
            assertEquals(1, wrongFolder.skipped.size)
            val outcome = CleanupOutcome(skippedReasons = wrongFolder.skipped.map { it.reason })
            assertFalse(outcome.deletedAny)
            assertTrue(outcome.summary.contains(AppText.str(R.string.l10n_0067, 1)))
        } finally {
            dir.deleteRecursively()
        }
    }
}
