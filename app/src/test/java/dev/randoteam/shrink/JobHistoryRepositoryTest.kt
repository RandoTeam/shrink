package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.db.JobHistoryEntity
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.HistoryFilter
import dev.randoteam.shrink.data.jobs.HistoryItem
import dev.randoteam.shrink.data.jobs.HistoryJson
import dev.randoteam.shrink.data.jobs.JobHistoryRepository
import dev.randoteam.shrink.data.jobs.StagingCleanup
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File

@RunWith(RobolectricTestRunner::class)
class JobHistoryRepositoryTest {
    private lateinit var db: ShrinkDatabase
    private lateinit var repo: JobHistoryRepository
    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun item(id: Long, kind: String, state: String = "pending", error: String? = null) = HistoryItem(
        id = id,
        name = "file$id.jpg",
        kind = kind,
        uri = "content://test/$id",
        folder = "Pictures/Camera",
        bucket = "Camera",
        dateMs = 1000L + id,
        sizeBytes = 1000L * id,
        width = 64,
        height = 48,
        durationMs = 0,
        mime = "image/jpeg",
        format = "jpg",
        state = state,
        error = error,
        outputUri = if (state == "succeeded") "content://media/out/$id" else null,
        outputBytes = if (state == "succeeded") 200L * id else 0,
    )

    @Before
    fun setUp() {
        db = Room.inMemoryDatabaseBuilder(context, ShrinkDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        repo = JobHistoryRepository(db.jobHistoryDao())
    }

    @After
    fun tearDown() {
        db.close()
    }

    @Test
    fun recordsStartPredictionFinishAndRetryableEntries() {
        val started = repo.recordStart("job-1", listOf(item(1, "photo"), item(2, "video")), "jxl", "mp4", 100, 500, 900)
        assertEquals("running", repo.find("job-1")!!.status)
        val updated = repo.updatePrediction(started, 120, 480, 880)
        assertEquals(480L, updated.predictedExpectedBytes)
        repo.recordFinish(
            updated,
            status = "partially_completed",
            items = listOf(item(1, "photo", "succeeded"), item(2, "video", "failed", "engine: encoder error")),
            savedBytes = 700,
            pauseReason = "user,thermal",
            message = "Завершено: 1 успешно, 1 с ошибками",
        )
        val record = repo.find("job-1")!!
        assertEquals("partially_completed", record.status)
        assertEquals(1, record.succeeded)
        assertEquals(1, record.failed)
        assertEquals(700, record.savedBytes)
        assertEquals("user,thermal", record.pauseReason)
        assertEquals("engine: encoder error", record.items[1].error)
        assertEquals(listOf(2L), record.retryableEntries.map { it.id })
        assertEquals(MediaKind.VIDEO, record.retryableEntries.first().kind)
        assertEquals(1, repo.list(HistoryFilter.PARTIAL).size)
        assertEquals(0, repo.list(HistoryFilter.COMPLETED).size)
        assertEquals(1, repo.list(HistoryFilter.ALL, "file2").size)
        assertEquals(0, repo.list(HistoryFilter.ALL, "missing").size)
        repo.delete("job-1")
        assertNull(repo.find("job-1"))
        assertEquals(0, repo.count())
    }

    @Test
    fun recoverInterruptedMarksRunningRowsAndSkipsWhenActive() {
        val started = repo.recordStart("job-live", listOf(item(1, "photo"), item(2, "photo", "succeeded")), "avif", "mp4", null, null, null)
        assertEquals(0, repo.recoverInterruptedIfStale(runningNow = true))
        assertEquals("running", repo.find("job-live")!!.status)

        val recovered = repo.recoverInterruptedIfStale(runningNow = false)
        assertEquals(1, recovered)
        val record = repo.find("job-live")!!
        assertEquals("interrupted", record.status)
        assertEquals("process_killed", record.pauseReason)
        assertEquals("interrupted", record.items[0].state)
        assertEquals("succeeded", record.items[1].state)
        assertTrue(record.message!!.contains("staging"))
        assertEquals("job-live", started.jobId)
    }

    @Test
    fun itemsJsonRoundTripsNullsAndFields() {
        val items = listOf(item(1, "photo", "failed", "io: denied"), item(2, "video", "succeeded"))
        val parsed = HistoryJson.itemsFromJson(HistoryJson.itemsToJson(items))
        assertEquals(items, parsed)
        assertTrue(HistoryJson.itemsFromJson("not-json").isEmpty())
    }

    @Test
    fun stagingCleanupRemovesJobDirsAndPartialFiles() {
        val cache = context.cacheDir
        val jobs = File(cache, "jobs/job-x/in").apply { mkdirs() }
        File(jobs, "file.bin").writeText("x")
        val partial = File(cache, "jobs/.shrink-part-file.jpg").apply { writeText("p") }
        assertTrue(partial.exists())
        val report = StagingCleanup.cleanStaging(context)
        assertTrue(report.removedJobs >= 1)
        assertTrue(report.removedParts >= 1)
        assertFalse(File(cache, "jobs/job-x").exists())
        assertFalse(partial.exists())
    }
}
