package dev.randoteam.shrink

import android.net.Uri
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.github.takahirom.roborazzi.captureRoboImage
import dev.randoteam.shrink.data.jobs.HistoryFilter
import dev.randoteam.shrink.data.jobs.HistoryItem
import dev.randoteam.shrink.data.jobs.HistoryRecord
import dev.randoteam.shrink.ui.history.HistoryContent
import dev.randoteam.shrink.ui.progress.ProgressContent
import dev.randoteam.shrink.ui.result.CleanupDialogContent
import dev.randoteam.shrink.ui.result.ResultScreen
import dev.randoteam.shrink.data.cleanup.CleanupCandidate
import dev.randoteam.shrink.data.cleanup.CleanupCompanionRef
import dev.randoteam.shrink.data.cleanup.CleanupPlan
import dev.randoteam.shrink.data.cleanup.CleanupScope
import dev.randoteam.shrink.data.cleanup.CleanupSelection
import dev.randoteam.shrink.data.cleanup.CleanupSkip
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ResultHistoryScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    private fun entry(id: Long, name: String, kind: MediaKind, mime: String, format: String) = MediaEntry(
        id = id,
        uri = Uri.parse("content://sample/$id"),
        kind = kind,
        name = name,
        folder = if (kind == MediaKind.PHOTO) "Pictures/Camera" else "Movies/Trips",
        bucket = if (kind == MediaKind.PHOTO) "Camera" else "Trips",
        dateMs = 1_700_000_000_000 + id,
        sizeBytes = if (kind == MediaKind.PHOTO) 4_500_000 else 18_000_000,
        width = 1920,
        height = 1080,
        durationMs = if (kind == MediaKind.VIDEO) 12_000 else 0,
        mime = mime,
        format = format,
    )

    private val photo = entry(1, "IMG_001.jpg", MediaKind.PHOTO, "image/jpeg", "jpg")
    private val video = entry(2, "trip.mp4", MediaKind.VIDEO, "video/mp4", "mp4")

    private val snapshot = ConversionSnapshot(
        running = false,
        finished = true,
        overallPercent = 100,
        activeWorkers = 0,
        userPaused = false,
        thermalHold = false,
        tempTenths = 41,
        tempNote = "Сенсор температуры недоступен: EXTRA_TEMPERATURE отсутствует",
        stopC = 45,
        resumeC = 42,
        workers = 2,
        limitReason = "Ограничение SoC-профиля: не более 4 фото одновременно",
        message = "Завершено: 1 успешно, 1 с ошибками",
        items = listOf(
            ItemSnapshot(photo, "succeeded", 100, null, "content://media/external/images/media/101", 1_100_000),
            ItemSnapshot(video, "failed", 40, "verification: ffprobe не подтвердил поток", null, 0),
        ),
        savedBytes = 3_400_000,
        beforeBytes = 22_500_000,
        succeeded = 1,
        failed = 1,
        cancelled = 0,
    )

    private fun sampleRecord(): HistoryRecord = HistoryRecord(
        jobId = "android-1700000000000-12345",
        createdAtMs = 1_700_000_000_000,
        finishedAtMs = 1_700_000_030_000,
        status = "partially_completed",
        totalItems = 2,
        photos = 1,
        videos = 1,
        succeeded = 1,
        failed = 1,
        cancelled = 0,
        beforeBytes = 22_500_000,
        savedBytes = 3_400_000,
        predictedLowBytes = 1_500_000,
        predictedExpectedBytes = 3_200_000,
        predictedHighBytes = 8_000_000,
        photoCodec = "avif",
        videoContainer = "mp4",
        pauseReason = "user,thermal",
        message = "Завершено: 1 успешно, 1 с ошибками",
        items = listOf(
            HistoryItem(1, "IMG_001.jpg", "photo", "content://sample/1", "Pictures/Camera", "Camera", 1_700_000_001_000, 4_500_000, 1920, 1080, 0, "image/jpeg", "jpg", "succeeded", null, "content://media/external/images/media/101", 1_100_000),
            HistoryItem(2, "trip.mp4", "video", "content://sample/2", "Movies/Trips", "Trips", 1_700_000_002_000, 18_000_000, 1920, 1080, 12_000, "video/mp4", "mp4", "failed", "verification: ffprobe не подтвердил поток", null, 0),
        ),
    )

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun resultCompletedLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    ResultScreen(
                        snapshot = snapshot,
                        estimates = CoreBridge.EstimateTotals(1_500_000, 3_200_000, 8_000_000, null),
                        onOpenLibrary = {}, onOpenPlan = {}, onOpenHistory = {},
                        onCompare = { _, _ -> }, onRetry = {},
                    )
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun historyPartiallyCompletedDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    HistoryContent(
                        records = listOf(sampleRecord()),
                        filter = HistoryFilter.ALL,
                        query = "",
                        loading = false,
                        error = null,
                        notice = null,
                        onFilter = {}, onQuery = {}, onRefresh = {}, onRetry = {},
                        onDelete = {}, onOpen = {}, onShare = {},
                    )
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun progressPausedLightPhone() {
        val paused = snapshot.copy(
            running = true, finished = false, overallPercent = 45, activeWorkers = 1, userPaused = true,
            thermalHold = false, message = "Пауза",
            items = listOf(
                ItemSnapshot(photo, "running", 40),
                ItemSnapshot(video, "paused", 50),
            ),
            succeeded = 0, failed = 0,
        )
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.fillMaxSize()) {
                        ProgressContent(paused, {}, {}, {}, {}, {}, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun cleanupDialogLightPhone() {
        val plan = CleanupPlan(
            eligible = listOf(
                CleanupCandidate(
                    entry = photo,
                    outputUri = "content://media/external/images/media/101",
                    outputBytes = 1_100_000,
                    companions = listOf(CleanupCompanionRef(2L, "IMG_001.MOV", "content://sample/2")),
                ),
            ),
            skipped = listOf(CleanupSkip(video, "Файл не подтверждён как успешный (статус failed)")),
            scope = CleanupSelection(),
        )
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.fillMaxSize().padding(16.dp)) {
                        CleanupDialogContent(
                            plan = plan,
                            selection = CleanupSelection(scope = CleanupScope.ALL, includeLiveCompanions = false, confirmed = false),
                            availableFolders = listOf("Pictures/Camera", "Movies/Trips"),
                            hasAnyCompanions = true,
                            notice = null,
                            onSelectionChange = {},
                            onConfirmChecked = {},
                            onConfirm = {},
                            onDismiss = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
