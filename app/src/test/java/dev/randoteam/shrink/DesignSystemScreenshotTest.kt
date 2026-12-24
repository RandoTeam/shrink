package dev.randoteam.shrink

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.github.takahirom.roborazzi.captureRoboImage
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.ShrinkSectionTitle
import dev.randoteam.shrink.ui.components.StatusBadge
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Roborazzi-эталоны дизайн-системы: light/dark, телефон/планшет (шаг 26). */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DesignSystemScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    @Composable
    private fun Sample() {
        Scaffold { padding ->
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(padding)
                    .verticalScroll(rememberScrollState())
                    .padding(ShrinkSpacing.md),
                verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
            ) {
                Text("Shrink", style = MaterialTheme.typography.displaySmall)
                ShrinkSectionTitle("Память и медиатека")
                ShrinkCard {
                    StorageMetricRow("Свободно", "42,5 ГиБ из 128 ГиБ")
                    StorageMetricRow("Найдено", "128 фото · 12 видео")
                    StorageMetricRow("Объём медиа", "3,8 ГиБ")
                    StorageMetricRow("Экономия", "≈ 2,1 ГиБ")
                }
                ShrinkCard {
                    Text("Дополнения", style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(ShrinkSpacing.xs))
                    StatusBadge("Live / Motion Photo: 2 из 5")
                    StatusBadge("HDR10: 1 из 12", emphasized = true)
                    Spacer(Modifier.height(ShrinkSpacing.xs))
                    Text("Будет сохранено (post-probe проверка)", style = MaterialTheme.typography.bodyMedium)
                }
                ShrinkCard {
                    Text("Пресеты", style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(ShrinkSpacing.xs))
                    androidx.compose.foundation.layout.Row(
                        horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
                    ) {
                        FilterChip(selected = true, onClick = {}, label = { Text("JPEG XL") })
                        FilterChip(selected = false, onClick = {}, label = { Text("AVIF") })
                        FilterChip(selected = false, onClick = {}, label = { Text("WebP") })
                    }
                    Spacer(Modifier.height(ShrinkSpacing.xs))
                    StorageMetricRow("10-бит", "вкл")
                    Switch(checked = true, onCheckedChange = {})
                }
                androidx.compose.foundation.layout.Row(
                    horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
                ) {
                    Button(onClick = {}) { Text("Начать конвертацию") }
                    OutlinedButton(onClick = {}) { Text("Настройки") }
                }
            }
        }
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun designSystemLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) { Sample() }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun designSystemDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) { Sample() }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w1280dp-h800dp-xhdpi")
    fun designSystemLightTablet() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) { Sample() }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
