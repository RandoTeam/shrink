package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.db.JobQueueEntity
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.ConversionPlanJson
import dev.randoteam.shrink.data.jobs.JobQueueRepository
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class PersistentJobQueueTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private var db: ShrinkDatabase? = null

    private fun plan(name: String = "queue-photo.jpg", id: Long = 77) = ConversionPlan(
        entries = listOf(
            MediaEntry(
                id = id,
                uri = Uri.parse("content://media/external/images/media/$id"),
                kind = MediaKind.PHOTO,
                name = name,
                folder = "Pictures/Camera",
                bucket = "Camera",
                dateMs = 1_700_000_000_000L,
                sizeBytes = 12_345,
                width = 640,
                height = 480,
                durationMs = 0,
                mime = "image/jpeg",
                format = "jpg",
                companionUris = listOf("content://media/companion/$id"),
            ),
        ),
        photo = PhotoConfig(
            codec = PhotoCodec.AVIF,
            lossless = true,
            quality = 73,
            effort = 4,
            resizeW = "320",
            resizeH = "",
            stripMetadata = true,
        ),
        video = VideoConfig(
            encoder = VideoEncoder.AOM_AV1,
            container = VideoContainer.WEBM,
            crf = 33,
            useBitrate = true,
            bitrateKbps = 900,
            preset = 8,
            tenBit = false,
            filmGrain = 0,
            filmGrainDenoise = true,
            denoise = 2,
            sharpen = 3,
            deband = false,
            resizeW = "",
            resizeH = "240",
            audio = AudioCodec.OPUS,
            audioKbps = 96,
        ),
        settings = AppSettings(
            powerMode = 5,
            smartPhoto = false,
            thermal = ThermalConfig(enabled = true, stopC = 43, resumeOverride = true, resumeC = 39),
            darkTheme = true,
            dynamicColor = false,
            chargingOnly = true,
            onboardingDone = true,
            outputMode = "saf",
            safTreeUri = "content://com.android.externalstorage.documents/tree/primary%3AShrink",
            layoutMode = OutputLayoutMode.CUSTOM,
            layoutPhotoSubfolder = "Pics",
            layoutVideoSubfolder = "Clips",
            layoutRules = listOf(
                LayoutRuleConfig(LayoutRuleMatch.FOLDER, "Camera", "CameraOut"),
                LayoutRuleConfig(LayoutRuleMatch.FILE, "IMG_1.jpg", "Single"),
            ),
            defaultPhotoPolicy = FeaturePolicy.REMOVE,
        ),
        featurePolicies = mapOf(
            "gps_location" to FeaturePolicy.REMOVE,
            "ultra_hdr_gainmap" to FeaturePolicy.PRESERVE,
        ),
    )

    private fun openDb(name: String = "queue-persist.db"): ShrinkDatabase =
        Room.databaseBuilder(context, ShrinkDatabase::class.java, name)
            .allowMainThreadQueries()
            .build()

    @Before
    fun setUp() {
        context.deleteDatabase("queue-persist.db")
        db = openDb()
    }

    @After
    fun tearDown() {
        db?.close()
        context.deleteDatabase("queue-persist.db")
    }

    @Test
    fun planJsonRoundTripsAllFieldsIncludingPoliciesAndCompanions() {
        val original = plan()
        val parsed = ConversionPlanJson.fromJson(ConversionPlanJson.toJson(original))
        assertNotNull(parsed)
        assertEquals(original, parsed)
        assertNull(ConversionPlanJson.fromJson("{not json"))
        assertNull(ConversionPlanJson.fromJson("{\"entries\":[]}"))
    }

    @Test
    fun roomQueueSurvivesDatabaseCloseAndPreservesFifo() {
        val repo = JobQueueRepository(db!!.jobQueueDao(), nowMs = { 1000L })
        val first = plan("first.jpg", 1)
        val second = plan("second.jpg", 2)
        repo.enqueue(first)
        repo.enqueue(second)
        assertEquals(2, repo.size())

        // Закрываем и открываем ту же файловую БД — очередь переживает смерть процесса.
        db!!.close()
        db = openDb()
        val reopened = JobQueueRepository(db!!.jobQueueDao())
        assertEquals(2, reopened.size())
        assertEquals(first, reopened.peek())
        assertEquals(first, reopened.poll())
        assertEquals(second, reopened.poll())
        assertNull(reopened.poll())
        assertEquals(0, reopened.size())
    }

    @Test
    fun corruptRowIsSkippedInsteadOfBlockingQueue() {
        val dao = db!!.jobQueueDao()
        dao.insert(JobQueueEntity(createdAtMs = 1, planJson = "{corrupt"))
        val good = plan("good.jpg", 9)
        dao.insert(JobQueueEntity(createdAtMs = 2, planJson = ConversionPlanJson.toJson(good)))
        val repo = JobQueueRepository(dao)
        assertEquals(good, repo.poll())
        assertNull(repo.peek())
        assertEquals(0, repo.size())
    }

    @Test
    fun clearRemovesAllPendingPlans() {
        val repo = JobQueueRepository(db!!.jobQueueDao())
        repo.enqueue(plan("a.jpg", 1))
        repo.enqueue(plan("b.jpg", 2))
        assertTrue(repo.size() > 0)
        repo.clear()
        assertEquals(0, repo.size())
    }
}
