package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.output.Naming
import dev.randoteam.shrink.data.output.OutputDestination
import dev.randoteam.shrink.data.output.OutputLayoutPlanner
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class StorageStatsTest {
    private fun entry(id: Long, kind: MediaKind, folder: String, size: Long, format: String) = MediaEntry(
        id = id,
        uri = Uri.parse("content://test/$id"),
        kind = kind,
        name = "f$id.$format",
        folder = folder,
        bucket = folder.substringAfterLast('/'),
        dateMs = id * 1000,
        sizeBytes = size,
        width = 100,
        height = 100,
        durationMs = if (kind == MediaKind.VIDEO) 1000 else 0,
        mime = if (kind == MediaKind.PHOTO) "image/$format" else "video/$format",
        format = format,
    )

    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun breakdownAggregatesTypesFoldersAndFormats() {
        val entries = listOf(
            entry(1, MediaKind.PHOTO, "Pictures/Camera", 100, "jpg"),
            entry(2, MediaKind.PHOTO, "Pictures/Camera", 300, "jpg"),
            entry(3, MediaKind.VIDEO, "Movies/Trips", 1000, "mp4"),
            entry(4, MediaKind.PHOTO, "Pictures/Downloads", 50, "png"),
        )
        val b = StorageStatsRepository.breakdown(entries)
        assertEquals(4, b.count)
        assertEquals(3, b.photos)
        assertEquals(1, b.videos)
        assertEquals(1450, b.totalBytes)
        assertEquals(450, b.photosBytes)
        assertEquals(1000, b.videosBytes)
        assertEquals(3, b.topFolders.size)
        assertEquals("Movies/Trips", b.topFolders.first().folder)
        assertEquals(1000, b.topFolders.first().bytes)
        assertEquals("Pictures/Camera", b.topFolders[1].folder)
        assertEquals(2, b.topFolders[1].count)
        assertEquals("mp4" to 1000L, b.byFormat.first())
        assertEquals("jpg" to 400L, b.byFormat[1])
    }

    @Test
    fun emptyBreakdownAndStorageDefaultsAreHonest() {
        val empty = StorageStatsRepository.breakdown(emptyList())
        assertEquals(0, empty.count)
        assertTrue(empty.topFolders.isEmpty())
        val stats = StorageStatsRepository.load(context, emptyList())
        assertEquals(0L, stats.estimateExpected)
        assertNull(stats.estimateError)
        assertNotNull(StorageStatsRepository.breakdown(listOf(entry(9, MediaKind.PHOTO, "", 7, ""))).topFolders)
    }

    @Test
    fun namingAndOutputDestinationValidation() {
        assertEquals("a_b_c_.jpg", Naming.sanitizeSegment(" a/b\\c:.jpg "))
        assertEquals("file", Naming.sanitizeSegment("..."))
        assertEquals("photo (2).avif", Naming.withCounter("photo.avif", 2))
        assertEquals("photo (1)", Naming.withCounter("photo", 1))
        val settings = AppSettings()
        assertEquals(OutputDestination.Mode.MEDIASTORE, OutputDestination.mode(settings))
        assertNull(OutputDestination.validate(context, settings))
        assertTrue(OutputDestination.label(settings).contains("Pictures/Shrink"))
        val saf = settings.copy(outputMode = OutputDestination.SAF)
        assertTrue(OutputDestination.validate(context, saf)!!.contains("не выбрана"))
        assertTrue(OutputLayoutPlanner.preflight(context, saf, 0)!!.contains("не выбрана"))
        assertNull(OutputLayoutPlanner.preflight(context, settings, 0))
        val huge = OutputLayoutPlanner.preflight(context, settings, Long.MAX_VALUE)
        assertNotNull(huge)
        assertTrue(huge!!.contains("Недостаточно места"))
    }
}
