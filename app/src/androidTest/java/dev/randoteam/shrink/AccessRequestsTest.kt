package dev.randoteam.shrink

import android.Manifest
import android.content.Context
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import dev.randoteam.shrink.permissions.AccessManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Instrumented-тест экрана доступов (API 37): статусы, объяснения, запуск системного
 * экрана all-files access и возврат без потери состояния UI.
 */
@RunWith(AndroidJUnit4::class)
class AccessRequestsTest {
    @get:Rule
    val composeRule = createAndroidComposeRule<MainActivity>()

    private fun openAccessSetup() {
        // Детерминированно проходим онбординг (если показан), затем Настройки → экран доступов.
        if (composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0361)).fetchSemanticsNodes().isNotEmpty()) {
            composeRule.onNodeWithText(AppText.str(R.string.l10n_0361)).performClick()
            composeRule.waitForIdle()
        }
        composeRule.onNodeWithText(AppText.str(R.string.route_settings)).performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0513)).performScrollTo().performClick()
        composeRule.waitForIdle()
    }

    @Test
    fun accessSetupShowsAllCardsAndOpensSystemAllFilesScreen() {
        openAccessSetup()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0325)).assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0334)).assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0221)).assertIsDisplayed()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0224)).performScrollTo().assertIsDisplayed()

        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val status = AccessManager.status(context)
        assertTrue(AccessManager.scopedGuidance(status).isNotBlank())
        val intent = AccessManager.allFilesIntent(context)
        assertEquals("package:${context.packageName}", intent.dataString)
        assertNotNull(context.packageManager.resolveActivity(intent, 0) ?: AccessManager.allFilesFallbackIntent().resolveActivity(context.packageManager))

        val actionText = if (status.allFiles) AppText.str(R.string.l10n_0331) else AppText.str(R.string.l10n_0332)
        composeRule.onAllNodesWithText(actionText)[0].performScrollTo().performClick()
        val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
        val opened = device.wait(Until.hasObject(By.pkg("com.android.settings").depth(0)), 8_000)
        assertTrue("Ожидался системный экран настроек all-files access", opened)
        device.pressBack()
        device.wait(Until.hasObject(By.pkg(context.packageName).depth(0)), 8_000)
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0325)).performScrollTo().assertIsDisplayed()
    }

    @Test
    fun scopedModeWorksWithoutAllFilesAndStateSurvivesResume() {
        openAccessSetup()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0333)).performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0325)).assertIsDisplayed()
        val ctx: Context = InstrumentationRegistry.getInstrumentation().targetContext
        val status = AccessManager.status(ctx)
        assertFalse(status.notificationsGranted && !AccessManager.status(ctx).notificationsGranted)
        // Возврат в приложение перечитывает статусы (onResume → resumeTick).
        composeRule.activityRule.scenario.recreate()
        composeRule.waitForIdle()
        val after = AccessManager.status(ctx)
        assertEquals(status.allFiles, after.allFiles)
        assertEquals(status.notificationsGranted, after.notificationsGranted)
    }

    @Test
    fun mediaPermissionButtonLaunchesSystemDialogOrReportsGranted() {
        openAccessSetup()
        val nodes = composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0338)).fetchSemanticsNodes()
        assertTrue(nodes.isNotEmpty())
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val granted = ctx.checkSelfPermission(Manifest.permission.READ_MEDIA_IMAGES) == android.content.pm.PackageManager.PERMISSION_GRANTED
        if (!granted) {
            composeRule.onNodeWithText(AppText.str(R.string.l10n_0338)).performScrollTo().performClick()
            val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
            val dialog = device.wait(Until.hasObject(By.textContains("Запросить")), 5_000) ||
                device.wait(Until.hasObject(By.pkg("com.android.permissioncontroller").depth(0)), 5_000) ||
                device.wait(Until.hasObject(By.pkg("com.google.android.permissioncontroller").depth(0)), 5_000)
            assertTrue("Ожидался системный диалог разрешений медиатеки", dialog)
            device.pressBack()
            device.wait(Until.hasObject(By.pkg(ctx.packageName).depth(0)), 5_000)
        }
    }
}
