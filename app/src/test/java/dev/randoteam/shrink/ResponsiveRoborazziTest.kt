package dev.randoteam.shrink

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import android.net.Uri
import com.github.takahirom.roborazzi.captureRoboImage
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.home.HomeContent
import dev.randoteam.shrink.ui.library.LibraryContent
import dev.randoteam.shrink.ui.library.LibraryFilter
import dev.randoteam.shrink.ui.library.LibrarySort
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Roborazzi 360/768/1280dp light/dark + крупный шрифт 200% (шаг 47). */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ResponsiveRoborazziTest {
    @get:Rule
    val composeRule = createComposeRule()

    private fun stats() = StorageStatsRepository.StorageStats(
        dataFree = 42_000_000_000,
        dataTotal = 128_000_000_000,
        externalFree = 52_000_000_000,
        externalTotal = 128_000_000_000,
        breakdown = StorageStatsRepository.Breakdown(
            count = 4, photos = 3, videos = 1, totalBytes = 27_300_000,
            photosBytes = 8_900_000, videosBytes = 18_400_000,
            topFolders = listOf(
                StorageStatsRepository.FolderBreakdown("Movies/Trips", 1, 18_400_000, 0, 1),
                StorageStatsRepository.FolderBreakdown("Pictures/Camera", 2, 8_000_000, 2, 0),
            ),
            byFormat = listOf("mp4" to 18_400_000L, "jpg" to 8_000_000L, "png" to 900_000L),
        ),
        estimateLow = 2_500_000, estimateExpected = 6_800_000, estimateHigh = 19_000_000, estimateError = null,
    )

    private val access = AccessManager.Status(false, true, false, true, true, false)

    private fun capture(widthQualifier: String, dark: Boolean, largeFont: Boolean = false) {
        composeRule.setContent {
            ShrinkTheme(darkTheme = dark, dynamicColor = false) {
                val density = LocalDensity.current
                CompositionLocalProvider(
                    LocalDensity provides Density(density.density, fontScale = if (largeFont) 2f else 1f),
                ) {
                    Surface(Modifier.fillMaxSize()) {
                        Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp).widthIn(max = 960.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            HomeContent(stats(), access, {}, {}, {}, {})
                        }
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun home360Light() = capture("360", dark = false)

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun home360Dark() = capture("360", dark = true)

    @Test
    @Config(qualifiers = "ru-w768dp-h1024dp-xhdpi")
    fun home768Light() = capture("768", dark = false)

    @Test
    @Config(qualifiers = "ru-w768dp-h1024dp-xhdpi")
    fun home768Dark() = capture("768", dark = true)

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun home1280Light() = capture("1280", dark = false)

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun home1280Dark() = capture("1280", dark = true)

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun home360LargeFont200() = capture("360", dark = false, largeFont = true)

    private fun sampleEntries(): List<MediaEntry> = listOf(
        MediaEntry(1, Uri.parse("content://sample/1"), MediaKind.PHOTO, "IMG_2026_001.jpg", "Pictures/Camera", "Camera", 1_700_000_100_000, 4_800_000, 4032, 3024, 0, "image/jpeg", "jpg"),
        MediaEntry(2, Uri.parse("content://sample/2"), MediaKind.PHOTO, "IMG_2026_002.jpg", "Pictures/Camera", "Camera", 1_700_000_200_000, 3_200_000, 4032, 3024, 0, "image/jpeg", "jpg"),
        MediaEntry(3, Uri.parse("content://sample/3"), MediaKind.VIDEO, "trip_clip.mp4", "Movies/Trips", "Trips", 1_700_000_300_000, 18_400_000, 3840, 2160, 12_000, "video/mp4", "mp4"),
    )

    private fun captureLibrary(dark: Boolean) {
        val entries = sampleEntries()
        composeRule.setContent {
            ShrinkTheme(darkTheme = dark, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    LibraryContent(
                        entries = entries,
                        visible = entries,
                        filteredCount = entries.size,
                        filteredStats = SelectionStats(3, 2, 1, entries.sumOf { it.sizeBytes }),
                        selectedIds = setOf(1L, 2L),
                        selectedBytes = entries[0].sizeBytes + entries[1].sizeBytes,
                        selectionError = null,
                        filter = LibraryFilter(kind = "all", sort = LibrarySort.NEWEST),
                        filterError = null,
                        loaded = true,
                        onKindChange = {}, onShowFilters = {}, onRefresh = {}, onToggle = {},
                        onSelectFiltered = {}, onClearSelection = {}, onLoadMore = {},
                        onRetryFilter = {}, onShowBasket = {}, onOpenPlan = {},
                        loadThumbnails = false,
                    )
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w1920dp-h1200dp-xhdpi")
    fun home1920Light() = capture("1920", dark = false)

    @Test
    @Config(qualifiers = "ru-w1920dp-h1200dp-xhdpi")
    fun home1920Dark() = capture("1920", dark = true)

    @Test
    @Config(qualifiers = "ru-w640dp-h360dp-xhdpi")
    fun homeLandscapeLight() = capture("640x360", dark = false)

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun libraryTabletTwoPaneLight() = captureLibrary(dark = false)

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun libraryTabletTwoPaneDark() = captureLibrary(dark = true)
}
