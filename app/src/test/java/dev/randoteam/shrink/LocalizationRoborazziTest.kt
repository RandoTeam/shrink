package dev.randoteam.shrink

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.github.takahirom.roborazzi.captureRoboImage
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.home.HomeContent
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Roborazzi-эталон английского default-интерфейса (G5.1). */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LocalizationRoborazziTest {
    @get:Rule
    val composeRule = createComposeRule()

    @Test
    @Config(qualifiers = "en-w360dp-h640dp-xhdpi")
    fun homeLightPhoneEnglish() {
        val entries = listOf(
            MediaEntry(1, android.net.Uri.parse("content://sample/1"), MediaKind.PHOTO, "IMG_2026_001.jpg", "Pictures/Camera", "Camera", 1_700_000_100_000, 4_800_000, 4032, 3024, 0, "image/jpeg", "jpg"),
            MediaEntry(3, android.net.Uri.parse("content://sample/3"), MediaKind.VIDEO, "trip_clip.mp4", "Movies/Trips", "Trips", 1_700_000_300_000, 18_400_000, 3840, 2160, 12_000, "video/mp4", "mp4"),
        )
        val stats = StorageStatsRepository.StorageStats(
            dataFree = 42_000_000_000,
            dataTotal = 128_000_000_000,
            externalFree = 52_000_000_000,
            externalTotal = 128_000_000_000,
            breakdown = StorageStatsRepository.breakdown(entries),
            estimateLow = 600_000,
            estimateExpected = 1_200_000,
            estimateHigh = 4_000_000,
            estimateError = null,
        )
        val access = AccessManager.Status(
            allFiles = false,
            notificationsGranted = true,
            batteryOptimizationIgnored = false,
            readImages = true,
            readVideo = true,
            userSelectedVisual = false,
        )
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        HomeContent(stats, access, {}, {}, {}, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
