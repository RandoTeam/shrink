package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.media.CachedFeatures
import dev.randoteam.shrink.data.media.FeatureCache
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class FeatureCacheTest {
    private lateinit var db: ShrinkDatabase
    private lateinit var cache: FeatureCache

    private fun entry(sizeBytes: Long = 1000L, dateMs: Long = 1_700_000_000_000L) = MediaEntry(
        id = 42L,
        uri = Uri.parse("content://media/external/images/media/42"),
        kind = MediaKind.PHOTO,
        name = "p.jpg",
        folder = "Pictures/1",
        bucket = "1",
        dateMs = dateMs,
        sizeBytes = sizeBytes,
        width = 10,
        height = 10,
        durationMs = 0L,
        mime = "image/jpeg",
        format = "jpg",
    )

    @Before
    fun setUp() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        db = Room.inMemoryDatabaseBuilder(context, ShrinkDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        cache = FeatureCache(db.mediaFeatureDao())
    }

    @After
    fun tearDown() {
        db.close()
    }

    @Test
    fun cachesFeaturesAndInvalidatesOnSizeOrDateModified() {
        val item = entry()
        assertNull(cache.get(item))
        cache.put(item, listOf("motion_photo", "gps_location"), null)
        assertEquals(1, cache.size())
        assertEquals(CachedFeatures(listOf("motion_photo", "gps_location"), null), cache.get(item))
        assertNull("size changed", cache.get(item.copy(sizeBytes = 1001L)))
        assertNull("date changed", cache.get(item.copy(dateMs = 1_700_000_000_001L)))

        // Обновление той же записи перезаписывает кэш.
        cache.put(item, emptyList(), null)
        assertEquals(CachedFeatures(emptyList(), null), cache.get(item))
        assertEquals(1, cache.size())
    }

    @Test
    fun cachesTypedProbeErrorInsteadOfEmptyList() {
        val item = entry()
        cache.put(item, emptyList(), "io: Permission denied")
        val cached = cache.get(item)
        assertNotNull(cached)
        assertEquals("io: Permission denied", cached?.error)
        assertEquals(emptyList<String>(), cached?.features)
        cache.delete(item.id)
        assertNull(cache.get(item))
        assertEquals(0, cache.size())
    }

    @Test
    fun clearEmptiesAllRows() {
        cache.put(entry(dateMs = 1L), listOf("icc_profile"), null)
        cache.put(entry(dateMs = 2L), listOf("exif_xmp"), null)
        assertEquals(1, cache.size())
        cache.clear()
        assertEquals(0, cache.size())
    }
}
