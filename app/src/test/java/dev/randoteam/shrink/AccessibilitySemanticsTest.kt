package dev.randoteam.shrink

import android.Manifest
import android.content.Context
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import androidx.compose.foundation.layout.Column as ComposeColumn
import dev.randoteam.shrink.ui.library.LibraryContent
import dev.randoteam.shrink.ui.library.LibraryFilter
import dev.randoteam.shrink.ui.library.LibrarySort
import dev.randoteam.shrink.ui.settings.SocPanelContent
import dev.randoteam.shrink.ui.theme.ShrinkDarkColorScheme
import dev.randoteam.shrink.ui.theme.ShrinkLightColorScheme
import dev.randoteam.shrink.data.power.TemperatureReading
import androidx.compose.material3.Surface
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.ui.compare.PhotoCompare
import dev.randoteam.shrink.ui.plan.FeatureRow
import dev.randoteam.shrink.ui.plan.FeatureSummaryViewModel
import dev.randoteam.shrink.ui.theme.ShrinkMotion
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

/** Доступность/TalkBack-семантика и reduce-motion (шаг 47). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "ru")
class AccessibilitySemanticsTest {
    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun photoCompareExposesShutterZoomAndModeSemantics() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface { PhotoCompare("content://before", "content://after", loadImages = false) }
            }
        }
        composeRule.onAllNodesWithContentDescription("Сравнение до/после", substring = true)[0].assertIsDisplayed()
        composeRule.onNodeWithContentDescription("Положение шторки 50 процентов").assertIsDisplayed()
        composeRule.onNodeWithContentDescription("Синхронный зум 100 процентов").assertIsDisplayed()
        composeRule.onNodeWithText("Шторка").assertIsDisplayed()
        composeRule.onNodeWithText("Панорама").assertIsDisplayed()
    }

    private fun relativeLuminance(color: Color): Double {
        fun channel(v: Float): Double {
            val c = v.toDouble()
            return if (c <= 0.04045) c / 12.92 else Math.pow((c + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * channel(color.red) + 0.7152 * channel(color.green) + 0.0722 * channel(color.blue)
    }

    private fun contrast(a: Color, b: Color): Double {
        val l1 = relativeLuminance(a)
        val l2 = relativeLuminance(b)
        val hi = maxOf(l1, l2)
        val lo = minOf(l1, l2)
        return (hi + 0.05) / (lo + 0.05)
    }

    @Test
    fun colorSchemeTextPairsMeetWcagAaContrast() {
        val schemes = mapOf("light" to ShrinkLightColorScheme, "dark" to ShrinkDarkColorScheme)
        for ((name, scheme) in schemes) {
            val pairs = listOf(
                "onPrimary/primary" to (scheme.onPrimary to scheme.primary),
                "onSurface/surface" to (scheme.onSurface to scheme.surface),
                "onSurfaceVariant/surfaceContainer" to (scheme.onSurfaceVariant to scheme.surfaceContainer),
                "error/surface" to (scheme.error to scheme.surface),
                "primary/surface" to (scheme.primary to scheme.surface),
            )
            for ((label, pair) in pairs) {
                val ratio = contrast(pair.first, pair.second)
                assertTrue("$name $label contrast=$ratio < 4.5", ratio >= 4.5)
            }
        }
    }

    @Test
    fun keyControlsExposeAtLeast48dpTouchTarget() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface {
                    Button(onClick = {}) { Text("OK") }
                }
            }
        }
        val density = ApplicationProvider.getApplicationContext<Context>().resources.displayMetrics.density
        val bounds = composeRule.onNodeWithText("OK").fetchSemanticsNode().touchBoundsInRoot
        assertTrue("touch target width=${bounds.width}px density=$density", bounds.width >= 48f * density - 0.5f)
        assertTrue("touch target height=${bounds.height}px density=$density", bounds.height >= 48f * density - 0.5f)
    }

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun wideLibraryUsesTwoPaneBasketAndKeepsSemantics() {
        val entries = listOf(
            MediaEntry(1, Uri.parse("content://sample/1"), MediaKind.PHOTO, "a.jpg", "Pictures/Camera", "Camera", 1L, 1000, 64, 48, 0, "image/jpeg", "jpg"),
            MediaEntry(2, Uri.parse("content://sample/2"), MediaKind.PHOTO, "b.jpg", "Pictures/Camera", "Camera", 2L, 2000, 64, 48, 0, "image/jpeg", "jpg"),
        )
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    LibraryContent(
                        entries = entries, visible = entries, filteredCount = 2,
                        filteredStats = SelectionStats(2, 2, 0, 3000),
                        selectedIds = setOf(1L, 2L), selectedBytes = 3000,
                        selectionError = null, filter = LibraryFilter(kind = "all", sort = LibrarySort.NEWEST),
                        filterError = null, loaded = true,
                        onKindChange = {}, onShowFilters = {}, onRefresh = {}, onToggle = {},
                        onSelectFiltered = {}, onClearSelection = {}, onLoadMore = {},
                        onRetryFilter = {}, onShowBasket = {}, onOpenPlan = {},
                        loadThumbnails = false,
                    )
                }
            }
        }
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0285, 2)).assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0289)).assertIsDisplayed()
        composeRule.onNodeWithContentDescription(AppText.str(R.string.l10n_0282, 2, formatBytes(3000))).assertIsDisplayed()
    }

    @Test
    fun socAndTemperatureControlsExposeDescriptions() {
        val soc = CoreBridge.SocResolution(
            profile = SocProfile.GENERIC,
            profileKey = "generic",
            displayName = "Generic",
            recommendedPowerMode = 3,
            maxPhotoWorkers = 4,
            isBigLittle = false,
            notes = emptyList(),
        )
        val flow = FlowDecision(4, 1, 4, 4, 4, 4, 4, "cpu", "ok")
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface {
                    SocPanelContent(
                        settings = AppSettings(powerMode = 3, smartPhoto = true),
                        soc = soc,
                        flow = flow,
                        cores = 8,
                        availRamBytes = 4L * 1024 * 1024 * 1024,
                        trimLevel = 0,
                        temperature = TemperatureReading.Available(350),
                        onChange = {},
                    )
                }
            }
        }
        composeRule.onNodeWithContentDescription(AppText.str(R.string.l10n_0547, 3, AppText.str(R.string.power_balanced))).assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0565).substringBefore("%"), substring = true).assertIsDisplayed()
    }

    @Test
    fun featureSwitchSemanticsReflectDisabledAndAvailableStates() {
        val disabledEntry = CoreBridge.FeaturePlanEntry("motion_photo", "Live / Motion Photo", 0, 3, "convertible", "preserve", "preserved", false, emptyList())
        val disabledRow = FeatureSummaryViewModel.Row("photo", disabledEntry, FeaturePolicy.PRESERVE, false, "не найдено")
        val availableEntry = disabledEntry.copy(feature = "icc_profile", title = "ICC", present = 2, available = true)
        val availableRow = FeatureSummaryViewModel.Row("photo", availableEntry, FeaturePolicy.PRESERVE, false, "будет сохранено")
        var toggled: Pair<String, FeaturePolicy>? = null
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface {
                    androidx.compose.foundation.layout.Column {
                        FeatureRow(disabledRow, onToggle = { toggled = "disabled" to it })
                        FeatureRow(availableRow, onToggle = { toggled = "available" to it })
                    }
                }
            }
        }
        val disabledSwitch = composeRule.onNodeWithContentDescription("Live / Motion Photo: 0 из 3, недоступно, файлов с дополнением нет")
        disabledSwitch.assertIsNotEnabled()
        val enabledSwitch = composeRule.onNodeWithContentDescription("ICC-профиль: 2 из 3, будет сохранено")
        enabledSwitch.assertIsEnabled()
        enabledSwitch.performClick()
        assertEquals("available" to FeaturePolicy.REMOVE, toggled)
    }

    @Test
    fun motionTokensRespectSystemReduceMotion() {
        val ctx: Context = ApplicationProvider.getApplicationContext()
        val resolver = ctx.contentResolver
        try {
            Settings.Global.putFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 0f)
            assertTrue(ShrinkMotion.reducedMotion(ctx))
            assertEquals(0, ShrinkMotion.duration(ctx, ShrinkMotion.MEDIUM_MS))
            Settings.Global.putFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
            assertFalse(ShrinkMotion.reducedMotion(ctx))
            assertEquals(250, ShrinkMotion.duration(ctx, ShrinkMotion.MEDIUM_MS))
        } finally {
            Settings.Global.putFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
        }
    }
}
