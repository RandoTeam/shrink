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
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.ui.settings.SocPanelContent
import dev.randoteam.shrink.ui.settings.ThermalSettingsContent
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ThermalSocScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val socResolution = CoreBridge.SocResolution(
        profile = SocProfile.SNAPDRAGON_8_ELITE,
        profileKey = "snapdragon8_elite",
        displayName = "Snapdragon 8 Elite (Gen 4)",
        recommendedPowerMode = 4,
        maxPhotoWorkers = 6,
        isBigLittle = false,
        threadLevels = listOf(
            CoreBridge.SocLevel("economy", 1, 1, listOf(0), listOf(0)),
            CoreBridge.SocLevel("light", 2, 2, listOf(0, 1), listOf(6, 7)),
            CoreBridge.SocLevel("balanced", 3, 4, listOf(0, 1, 2, 3), listOf(6, 7, 4, 5)),
            CoreBridge.SocLevel("fast", 4, 6, listOf(0, 1, 2, 3, 4, 5), listOf(6, 7, 4, 5, 2, 3)),
            CoreBridge.SocLevel("maximum", 5, 8, listOf(0, 1, 2, 3, 4, 5, 6, 7), listOf(0, 1, 2, 3, 4, 5, 6, 7)),
        ),
        maxFreqKhz = listOf(3_530_000, 3_530_000, 4_320_000, 4_320_000),
        capacities = listOf(512, 512, 1024, 1024),
        onlineCores = 8,
        notes = listOf("online: 8 из 8 ядер"),
    )

    private val flow = FlowDecision(
        workers = 4,
        threadsPerWorker = 1,
        cpuLimit = 4,
        ramLimit = 4,
        tempLimit = 3,
        socLimit = 6,
        queueLimit = 6,
        limiting = "temperature",
        reason = "Ограничение температуры: temp_limit=3 (головной запас 30%)",
    )

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun thermalSettingsValidAndSensorAvailablePhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        ThermalSettingsContent(
                            settings = AppSettings(thermal = ThermalConfig(enabled = true, stopC = 45)),
                            status = CoreBridge.ThermalStatus(true, 42, null),
                            reading = TemperatureReading.Available(425),
                            onChange = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun thermalSettingsInvalidManualAndSensorUnavailableDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        ThermalSettingsContent(
                            settings = AppSettings(thermal = ThermalConfig(enabled = true, stopC = 45, resumeOverride = true, resumeC = 45)),
                            status = CoreBridge.ThermalStatus(false, 0, "resume_celsius=45 должен быть ниже stop_celsius=45"),
                            reading = TemperatureReading.Unavailable("EXTRA_TEMPERATURE отсутствует в трансляции батареи"),
                            onChange = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun socPanelEliteLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        SocPanelContent(
                            settings = AppSettings(powerMode = 3, smartPhoto = true),
                            soc = socResolution,
                            flow = flow,
                            cores = 8,
                            availRamBytes = 4_200_000_000,
                            trimLevel = 0,
                            temperature = TemperatureReading.Available(415),
                            onChange = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun socPanelGenericUnavailableLightDark() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
                        SocPanelContent(
                            settings = AppSettings(powerMode = 1, smartPhoto = false),
                            soc = CoreBridge.SocResolution(
                                profile = SocProfile.GENERIC,
                                profileKey = "generic",
                                displayName = "Универсальный профиль",
                                recommendedPowerMode = 3,
                                maxPhotoWorkers = 4,
                                notes = listOf("cpu_capacity не читается — capacities неизвестны"),
                            ),
                            flow = flow.copy(workers = 1, threadsPerWorker = 1, limiting = "smart_off", reason = "Умный многопоточный режим выключен"),
                            cores = 4,
                            availRamBytes = null,
                            trimLevel = 40,
                            temperature = TemperatureReading.Unavailable("нет датчика"),
                            onChange = {},
                        )
                    }
                }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
