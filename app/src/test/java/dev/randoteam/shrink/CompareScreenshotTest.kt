package dev.randoteam.shrink

import android.net.Uri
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
import dev.randoteam.shrink.ui.compare.MetricsPanel
import dev.randoteam.shrink.ui.compare.PhotoCompare
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class CompareScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val entry = MediaEntry(
        id = 1,
        uri = Uri.parse("content://sample/1"),
        kind = MediaKind.PHOTO,
        name = "IMG_compare.jpg",
        folder = "Pictures/Camera",
        bucket = "Camera",
        dateMs = 1_700_000_000_000,
        sizeBytes = 4_800_000,
        width = 1920,
        height = 1080,
        durationMs = 0,
        mime = "image/jpeg",
        format = "jpg",
    )

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun photoCompareShutterZoomLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        PhotoCompare(beforeUri = "content://before/1", afterUri = "content://after/1", aspectRatio = 16f / 9f, loadImages = false)
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun metricsPanelDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        MetricsPanel(
                            entry = entry,
                            outputUri = "content://media/external/images/media/555",
                            outputBytes = 1_100_000,
                            outputFormat = "avif",
                            result = CoreBridge.MetricsResult(
                                width = 1920, height = 1080, psnrDb = 38.24, ssim = 0.9654,
                                meanAbsDiff = 2.135, identical = false, comparedPixels = 2_073_600,
                            ),
                            loading = false,
                            error = null,
                            onRequestMetrics = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
