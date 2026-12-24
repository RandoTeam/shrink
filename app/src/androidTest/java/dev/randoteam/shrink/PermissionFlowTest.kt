package dev.randoteam.shrink

import android.content.Context
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import dev.randoteam.shrink.permissions.AccessManager
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Instrumented PermissionFlowTest (API 37, шаг 32): Photo Picker/SAF/уведомления/батарея
 * запускаются только по нажатию, открывают системный UI и возвращаются без падения.
 */
@RunWith(AndroidJUnit4::class)
class PermissionFlowTest {
    @get:Rule
    val composeRule = createAndroidComposeRule<MainActivity>()

    private fun openAccessSetup() {
        if (composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0361)).fetchSemanticsNodes().isNotEmpty()) {
            composeRule.onNodeWithText(AppText.str(R.string.l10n_0361)).performClick()
            composeRule.waitForIdle()
        }
        composeRule.onNodeWithText(AppText.str(R.string.route_settings)).performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0513)).performScrollTo().performClick()
        composeRule.waitForIdle()
    }

    private fun waitForSystemUiThenReturn(device: UiDevice, ctx: Context) {
        val deadline = System.currentTimeMillis() + 8_000
        var other = false
        while (System.currentTimeMillis() < deadline) {
            if (device.currentPackageName != ctx.packageName) {
                other = true
                break
            }
            Thread.sleep(100)
        }
        assertNotEquals("Ожидался системный UI", ctx.packageName, device.currentPackageName)
        assertTrue("Системный UI не открылся", other)
        device.pressBack()
        val backDeadline = System.currentTimeMillis() + 8_000
        while (System.currentTimeMillis() < backDeadline && device.currentPackageName != ctx.packageName) {
            Thread.sleep(250)
            // DocumentsUI может открыть вложенный экран (например, сохранённую SAF-папку) — back ещё раз.
            if (device.currentPackageName != ctx.packageName) runCatching { device.pressBack() }
        }
        composeRule.waitForIdle()
    }

    @Test
    fun photoPickerAndSafOpenWithoutPermissions() {
        openAccessSetup()
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        composeRule.onNodeWithText("Photo Picker").performScrollTo().performClick()
        waitForSystemUiThenReturn(device, ctx)
        composeRule.onNodeWithText("Photo Picker").performScrollTo().assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0339)).performScrollTo().performClick()
        waitForSystemUiThenReturn(device, ctx)
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0339)).performScrollTo().assertIsDisplayed()
    }

    @Test
    fun notificationRequestOrSettingsReturnsToAccessScreen() {
        openAccessSetup()
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val status = AccessManager.status(ctx)
        if (!status.notificationsGranted) {
            val request = composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0341))[0]
            request.performScrollTo().performClick()
            waitForSystemUiThenReturn(device, ctx)
        }
        val refresh = composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0333))[0]
        refresh.performScrollTo().performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0325)).assertIsDisplayed()
    }

    @Test
    fun batteryOptimizationActionAndRefreshKeepState() {
        openAccessSetup()
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val status = AccessManager.status(ctx)
        val buttonText = if (status.batteryOptimizationIgnored) AppText.str(R.string.l10n_0347) else AppText.str(R.string.l10n_0348)
        composeRule.onNodeWithText(buttonText).performScrollTo().performClick()
        if (!status.batteryOptimizationIgnored) {
            val deadline = System.currentTimeMillis() + 5_000
            while (System.currentTimeMillis() < deadline && device.currentPackageName == ctx.packageName) Thread.sleep(100)
            if (device.currentPackageName != ctx.packageName) {
                device.pressBack()
                Thread.sleep(300)
            }
        }
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0224)).performScrollTo().assertIsDisplayed()
        val after = AccessManager.status(ctx)
        assertTrue(AccessManager.scopedGuidance(after).isNotBlank())
    }
}
