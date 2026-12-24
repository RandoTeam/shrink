package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.media.FeatureCache
import dev.randoteam.shrink.data.media.FeatureProbeRepository
import dev.randoteam.shrink.data.media.FeatureSummaryMapper
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class FeatureProbeRepositoryTest {
    private lateinit var db: ShrinkDatabase
    private lateinit var repo: FeatureProbeRepository
    private lateinit var cache: FeatureCache

    private fun entry(id: Long) = MediaEntry(
        id = id,
        uri = Uri.parse("content://shrink.test/photo/$id"),
        kind = MediaKind.PHOTO,
        name = "p$id.jpg",
        folder = "Pictures/1",
        bucket = "1",
        dateMs = 1000L + id,
        sizeBytes = 100L + id,
        width = 64,
        height = 48,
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
        repo = FeatureProbeRepository(context, cache)
    }

    @After
    fun tearDown() {
        db.close()
    }

    @Test
    fun cachedFeaturesAreReturnedWithoutProbingAndBatchReportsProgress() {
        val first = entry(1L)
        cache.put(first, listOf("motion_photo", "gps_location"), null)
        val hit = repo.probe(first)
        assertEquals(listOf("motion_photo", "gps_location"), hit.features)
        assertEquals(null, hit.error)

        val progress = mutableListOf<Pair<Int, Int>>()
        val batch = repo.probeBatch(listOf(first), onProgress = { done, total -> progress += done to total })
        assertEquals(1, batch.size)
        assertEquals(listOf(1 to 1), progress)
        assertEquals(listOf("motion_photo", "gps_location"), batch[first.id]?.features)
    }

    @Test
    fun batchStopsImmediatelyWhenCancelled() {
        val progress = mutableListOf<Pair<Int, Int>>()
        val batch = repo.probeBatch(
            listOf(entry(2L), entry(3L)),
            onProgress = { done, total -> progress += done to total },
            isCancelled = { true },
        )
        assertTrue(batch.isEmpty())
        assertTrue(progress.isEmpty())
    }

    @Test
    fun summaryMapperFormatsCountersAndBlockedState() {
        val entry = CoreBridge.FeaturePlanEntry(
            feature = "motion_photo",
            title = "Live / Motion Photo",
            present = 2,
            total = 5,
            compatible = "incompatible",
            policy = "preserve",
            outcome = "blocked",
            available = true,
            affectedFileIds = listOf("1", "2"),
        )
        assertEquals("Live / Motion Photo: 2 из 5", FeatureSummaryMapper.counterText(entry))
        val blockedPlan = CoreBridge.FeaturePlanView(false, listOf(entry), listOf("reason"), null)
        assertTrue(FeatureSummaryMapper.blocked(blockedPlan))
        val allowedPlan = CoreBridge.FeaturePlanView(true, listOf(entry.copy(outcome = "preserved")), emptyList(), null)
        assertFalse(FeatureSummaryMapper.blocked(allowedPlan))
    }
}
