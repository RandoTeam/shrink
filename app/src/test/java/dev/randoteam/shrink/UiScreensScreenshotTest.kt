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
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.home.HomeContent
import dev.randoteam.shrink.ui.library.FilterSheet
import dev.randoteam.shrink.ui.library.LibraryContent
import dev.randoteam.shrink.ui.library.LibraryFilter
import dev.randoteam.shrink.ui.library.LibrarySort
import dev.randoteam.shrink.ui.output.LayoutPanel
import dev.randoteam.shrink.ui.plan.FeaturePanel
import dev.randoteam.shrink.ui.plan.FeatureSummaryViewModel
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Roborazzi-эталоны экранов Home/Library/Plan (шаги 30/31/34/36/47). */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class UiScreensScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    private fun sampleEntries(): List<MediaEntry> = listOf(
        MediaEntry(1, Uri.parse("content://sample/1"), MediaKind.PHOTO, "IMG_2026_001.jpg", "Pictures/Camera", "Camera", 1_700_000_100_000, 4_800_000, 4032, 3024, 0, "image/jpeg", "jpg"),
        MediaEntry(2, Uri.parse("content://sample/2"), MediaKind.PHOTO, "IMG_2026_002.jpg", "Pictures/Camera", "Camera", 1_700_000_200_000, 3_200_000, 4032, 3024, 0, "image/jpeg", "jpg"),
        MediaEntry(3, Uri.parse("content://sample/3"), MediaKind.VIDEO, "trip_clip.mp4", "Movies/Trips", "Trips", 1_700_000_300_000, 18_400_000, 3840, 2160, 12_000, "video/mp4", "mp4"),
        MediaEntry(4, Uri.parse("content://sample/4"), MediaKind.PHOTO, "scan_receipt.png", "Pictures/Scans", "Scans", 1_700_000_400_000, 900_000, 1240, 1750, 0, "image/png", "png"),
    )

    private val sampleBreakdown = StorageStatsRepository.breakdown(sampleEntries())

    private fun sampleHomeStats() = StorageStatsRepository.StorageStats(
        dataFree = 42_000_000_000,
        dataTotal = 128_000_000_000,
        externalFree = 52_000_000_000,
        externalTotal = 128_000_000_000,
        breakdown = sampleBreakdown,
        estimateLow = 600_000,
        estimateExpected = 1_200_000,
        estimateHigh = 4_000_000,
        estimateError = null,
    )

    private val sampleAccess = AccessManager.Status(
        allFiles = false,
        notificationsGranted = true,
        batteryOptimizationIgnored = false,
        readImages = true,
        readVideo = true,
        userSelectedVisual = false,
    )

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun homeLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        HomeContent(sampleHomeStats(), sampleAccess, {}, {}, {}, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun homeDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        HomeContent(sampleHomeStats(), sampleAccess.copy(allFiles = true), {}, {}, {}, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun libraryLoadedWithSelectionLightPhone() {
        val entries = sampleEntries()
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    LibraryContent(
                        entries = entries,
                        visible = entries,
                        filteredCount = entries.size,
                        filteredStats = SelectionStats(4, 3, 1, entries.sumOf { it.sizeBytes }),
                        selectedIds = setOf(1L, 3L),
                        selectedBytes = entries[0].sizeBytes + entries[2].sizeBytes,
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
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun libraryEmptyErrorStatePhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    LibraryContent(
                        entries = emptyList(),
                        visible = emptyList(),
                        filteredCount = 0,
                        filteredStats = SelectionStats(),
                        selectedIds = emptySet(),
                        selectedBytes = 0,
                        selectionError = null,
                        filter = LibraryFilter(),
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
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun featurePanelBlockedLightPhone() {
        val entries = sampleEntries()
        val photoPlan = CoreBridge.FeaturePlanView(
            allowed = false,
            entries = listOf(
                CoreBridge.FeaturePlanEntry("motion_photo", "Live / Motion Photo", 2, 2, "incompatible", "preserve", "blocked", true, listOf("1", "2")),
                CoreBridge.FeaturePlanEntry("gain_map", "Ultra HDR / gain map", 0, 2, "compatible", "preserve", "preserved", false, emptyList()),
            ),
            reasons = listOf("motion_photo incompatible with avif under preserve"),
            error = null,
        )
        val summary = FeatureSummaryViewModel.summarize(photoPlan, CoreBridge.FeaturePlanView(true, emptyList(), emptyList(), null), emptyMap(), emptyMap(), false)
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        FeaturePanel(summary, entries, { _, _ -> }, {}, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun layoutPanelTabletLight() {
        val entries = sampleEntries()
        val settings = AppSettings(layoutMode = OutputLayoutMode.BY_TYPE)
        val layout = CoreBridge.LayoutPlanView(
            entries = listOf(
                CoreBridge.LayoutRow("1", "Photos/IMG_2026_001.avif", "IMG_2026_001.avif", "Photos"),
                CoreBridge.LayoutRow("3", "Videos/trip_clip.av1.mp4", "trip_clip.av1.mp4", "Videos"),
            ),
            error = null,
            folders = listOf(
                CoreBridge.LayoutFolder("Photos", 1, 1, 4_800_000),
                CoreBridge.LayoutFolder("Videos", 1, 1, 18_400_000),
            ),
        )
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp)) {
                        LayoutPanel(settings, layout, entries, {})
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
