package dev.randoteam.shrink

import android.content.Context
import android.content.pm.ServiceInfo
import android.net.Uri
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.JobQueueRepository
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File

@RunWith(RobolectricTestRunner::class)
class ServiceTimeoutTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun plan(): ConversionPlan {
        val file = File(context.cacheDir, "timeout-input.jpg").apply { writeText("fake") }
        val entry = MediaEntry(
            id = 501,
            uri = Uri.fromFile(file),
            kind = MediaKind.PHOTO,
            name = "timeout-input.jpg",
            folder = "Pictures/Timeout",
            bucket = "Timeout",
            dateMs = 1_700_000_000_000L,
            sizeBytes = file.length(),
            width = 64,
            height = 48,
            durationMs = 0,
            mime = "image/jpeg",
            format = "jpg",
        )
        return ConversionPlan(
            entries = listOf(entry),
            photo = PhotoConfig(),
            video = VideoConfig(),
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()),
            featurePolicies = emptyMap(),
        )
    }

    @After
    fun tearDown() {
        context.deleteDatabase("shrink.db")
    }

    @Test
    fun onTimeoutRecordsFgsTimeoutCleansStagingClearsQueueAndStops() {
        context.deleteDatabase("shrink.db")
        val jobsDir = File(context.cacheDir, "jobs/timeout-job").apply { mkdirs() }
        val staging = File(jobsDir, ".shrink-part-out.jpg").apply { writeText("partial") }
        assertTrue(staging.exists())

        val controller = Robolectric.buildService(ConversionService::class.java).create()
        val service = controller.get()
        val jobPlan = plan()
        // Очередь с ожидающим планом должна быть очищена при таймауте.
        val queueDb = Room.databaseBuilder(context, ShrinkDatabase::class.java, "shrink.db")
            .allowMainThreadQueries().build()
        JobQueueRepository(queueDb.jobQueueDao()).enqueue(jobPlan)
        queueDb.close()

        val jobId = service.seedRunningJobForTimeoutTest(jobPlan)
        service.onTimeout(42, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING)

        val record = service.historyRecordForTest(jobId)
        assertNotNull("история таймаута не записана", record)
        assertEquals("cancelled", record!!.status)
        assertEquals(ConversionService.PAUSE_REASON_FGS_TIMEOUT, record.pauseReason)
        assertEquals(ConversionService.FGS_TIMEOUT_MESSAGE, record.message)
        assertEquals(1, record.items.size)
        assertEquals("cancelled", record.items.single().state)
        assertEquals(ConversionService.FGS_TIMEOUT_MESSAGE, record.items.single().error)
        assertTrue("staging не очищен", !staging.exists())
        assertTrue("каталог задания не очищен", !jobsDir.exists())
        assertTrue("сервис должен остановиться через stopSelf", shadowOf(service).isStoppedBySelf)

        val checkDb = Room.databaseBuilder(context, ShrinkDatabase::class.java, "shrink.db")
            .allowMainThreadQueries().build()
        assertEquals(0, checkDb.jobQueueDao().count())
        checkDb.close()
        controller.destroy()
    }
}
