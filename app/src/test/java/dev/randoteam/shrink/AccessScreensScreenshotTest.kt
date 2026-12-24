package dev.randoteam.shrink

import androidx.compose.material3.Surface
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.github.takahirom.roborazzi.captureRoboImage
import dev.randoteam.shrink.ui.onboarding.AccessSetupScreen
import dev.randoteam.shrink.ui.onboarding.OnboardingScreen
import dev.randoteam.shrink.ui.theme.ShrinkTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Roborazzi-эталоны онбординга и экрана доступов (шаги 27/32). */
@RunWith(AndroidJUnit4::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AccessScreensScreenshotTest {
    @get:Rule
    val composeRule = createComposeRule()

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun onboardingLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface { OnboardingScreen(onOpenAccessSetup = {}, onContinueScoped = {}) }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun accessSetupLightPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = false, dynamicColor = false) {
                Surface { AccessSetupScreen(resumeTick = 0, firstRun = true, onDone = {}) }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }

    @Test
    @Config(qualifiers = "ru-w360dp-h640dp-xhdpi")
    fun accessSetupDarkPhone() {
        composeRule.setContent {
            ShrinkTheme(darkTheme = true, dynamicColor = false) {
                Surface { AccessSetupScreen(resumeTick = 0, firstRun = false, onDone = {}) }
            }
        }
        composeRule.onRoot().captureRoboImage()
    }
}
