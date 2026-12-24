package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.media.SelectionStore
import dev.randoteam.shrink.ui.library.DatePreset
import dev.randoteam.shrink.ui.library.LibraryFilter
import dev.randoteam.shrink.ui.library.LibraryQueryBuilder
import dev.randoteam.shrink.ui.library.LibrarySort
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class LibraryFiltersTest {
    private val now = 2_000_000_000_000L
    private val day = 86_400_000L

    @Test
    fun buildsRustSelectionQueryJsonWithAllFilters() {
        val filter = LibraryFilter(
            kind = "photo",
            textQuery = "  cam ",
            folderQuery = "Pictures/Camera, Camera",
            formatQuery = ".JPG, png",
            minSizeMiB = "2",
            maxSizeMiB = "5",
            datePreset = DatePreset.CUSTOM,
            dateFromDaysAgo = "10",
            dateToDaysAgo = "1",
        )
        val json = JSONObject(LibraryQueryBuilder.toJson(filter, now))
        assertEquals(listOf("photo"), json.getJSONArray("kinds").let { a -> (0 until a.length()).map { a.getString(it) } })
        assertEquals("cam", json.getString("text_query"))
        assertEquals(listOf("Pictures/Camera", "Camera"), json.getJSONArray("folders").let { a -> (0 until a.length()).map { a.getString(it) } })
        assertEquals(listOf("jpg", "png"), json.getJSONArray("formats").let { a -> (0 until a.length()).map { a.getString(it) } })
        assertEquals(2L * 1024 * 1024, json.getLong("min_size_bytes"))
        assertEquals(5L * 1024 * 1024, json.getLong("max_size_bytes"))
        assertEquals(now - 10 * day, json.getLong("date_from_ms"))
        assertEquals(now - 1 * day, json.getLong("date_to_ms"))
    }

    @Test
    fun datePresetsAndEmptyFilterProduceExpectedBounds() {
        val any = JSONObject(LibraryQueryBuilder.toJson(LibraryFilter(), now))
        assertFalse(any.has("kinds"))
        assertFalse(any.has("date_from_ms"))
        assertFalse(any.has("date_to_ms"))
        assertFalse(any.has("text_query"))

        val week = JSONObject(LibraryQueryBuilder.toJson(LibraryFilter(datePreset = DatePreset.DAYS_7), now))
        assertEquals(now - 7 * day, week.getLong("date_from_ms"))
        assertEquals(now, week.getLong("date_to_ms"))
        val year = JSONObject(LibraryQueryBuilder.toJson(LibraryFilter(datePreset = DatePreset.DAYS_365), now))
        assertEquals(now - 365 * day, year.getLong("date_from_ms"))

        val customOnlyFrom = JSONObject(LibraryQueryBuilder.toJson(LibraryFilter(datePreset = DatePreset.CUSTOM, dateFromDaysAgo = "3"), now))
        assertEquals(now - 3 * day, customOnlyFrom.getLong("date_from_ms"))
        assertFalse(customOnlyFrom.has("date_to_ms"))
        assertNull(LibraryQueryBuilder.dateBounds(LibraryFilter(kind = "video"), now).first)
        assertEquals(now, LibraryQueryBuilder.dateBounds(LibraryFilter(datePreset = DatePreset.DAYS_30), now).second)
    }

    @Test
    fun idsJsonIsSortedAndDeterministic() {
        val raw = LibraryQueryBuilder.idsJson(setOf(7L, 10L, 2L))
        assertTrue(raw.contains("\"ids\""))
        val parsed = JSONObject(raw)
        val arr = parsed.getJSONArray("ids")
        // Числовая сортировка: 2, 7, 10.
        assertEquals(listOf("2", "7", "10"), (0 until arr.length()).map { arr.getString(it) })
    }

    @Test
    fun sortsEntriesAndCountsActiveFilters() {
        fun entry(id: Long, name: String, size: Long, date: Long) = MediaEntry(
            id = id,
            uri = Uri.parse("content://test/$id"),
            kind = MediaKind.PHOTO,
            name = name,
            folder = "Pictures",
            bucket = "Pictures",
            dateMs = date,
            sizeBytes = size,
            width = 1,
            height = 1,
            durationMs = 0,
            mime = "image/jpeg",
            format = "jpg",
        )
        val list = listOf(entry(1, "b.jpg", 10, 100), entry(2, "a.jpg", 30, 300), entry(3, "C.jpg", 20, 200))
        assertEquals(listOf(2L, 3L, 1L), LibraryQueryBuilder.sort(list, LibrarySort.NEWEST).map { it.id })
        assertEquals(listOf(1L, 3L, 2L), LibraryQueryBuilder.sort(list, LibrarySort.OLDEST).map { it.id })
        assertEquals(listOf(2L, 3L, 1L), LibraryQueryBuilder.sort(list, LibrarySort.LARGEST).map { it.id })
        assertEquals(listOf(1L, 3L, 2L), LibraryQueryBuilder.sort(list, LibrarySort.SMALLEST).map { it.id })
        assertEquals(listOf(2L, 1L, 3L), LibraryQueryBuilder.sort(list, LibrarySort.NAME).map { it.id })
        assertEquals(0, LibraryFilter().activeFilterCount)
        assertEquals(2, LibraryFilter(kind = "video", minSizeMiB = "10").activeFilterCount)
    }

    @Test
    fun selectionStorePersistsAndClears() {
        val ctx: Context = ApplicationProvider.getApplicationContext()
        val store = SelectionStore(ctx)
        store.clear()
        assertTrue(store.load().isEmpty())
        store.save(setOf(5L, 2L, 9L))
        assertEquals(setOf(2L, 5L, 9L), store.load())
        store.clear()
        assertTrue(store.load().isEmpty())
    }
}
