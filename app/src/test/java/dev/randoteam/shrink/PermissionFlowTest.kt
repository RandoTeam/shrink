package dev.randoteam.shrink

import android.Manifest
import android.content.Context
import android.provider.Settings
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.permissions.AccessManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Unit-тесты логики доступов/навигации (шаг 32): чистые состояния, intents, сохранение настроек. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class PermissionFlowTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun guidanceCoversGrantedScopedAndRestricted() {
        val granted = AccessManager.Status(true, true, true, false, false, false)
        assertEquals("Доступ ко всей памяти разрешён: доступны все папки.", AccessManager.scopedGuidance(granted))

        val scoped = AccessManager.Status(false, false, false, true, false, false)
        assertTrue(scoped.scopedFallback)
        assertTrue(scoped.fullAccessOrScoped)
        assertTrue(AccessManager.scopedGuidance(scoped).contains("scoped-режим"))

        val restricted = AccessManager.Status(false, false, false, false, false, false)
        assertFalse(restricted.scopedFallback)
        assertFalse(restricted.fullAccessOrScoped)
        assertTrue(AccessManager.scopedGuidance(restricted).contains("Photo Picker"))
    }

    @Test
    fun grantedMediaContainsOnlyGrantedPermissions() {
        assertEquals(
            setOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED),
            AccessManager.grantedMedia(images = true, video = false, userSelected = true),
        )
        assertTrue(AccessManager.grantedMedia(false, false, false).isEmpty())
    }

    @Test
    fun systemIntentsHaveExpectedActionsAndPackageUri() {
        val all = AccessManager.allFilesIntent(context)
        assertEquals(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, all.action)
        assertEquals("package:${context.packageName}", all.dataString)
        assertNotNull(all.flags and android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
        assertEquals(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION, AccessManager.allFilesFallbackIntent().action)

        val battery = AccessManager.batteryIntent(context)
        assertEquals(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, battery.action)
        assertEquals("package:${context.packageName}", battery.dataString)
        assertEquals(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS, AccessManager.batteryFallbackIntent().action)

        assertEquals(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, AccessManager.appDetailsIntent(context).action)
        assertEquals(Settings.ACTION_APP_NOTIFICATION_SETTINGS, AccessManager.notificationsSettingsIntent(context).action)
    }

    @Test
    fun statusIsConsistentAndNeverThrowsInScopedMode() {
        val status = AccessManager.status(context)
        assertEquals(status.allFiles || status.scopedFallback, status.fullAccessOrScoped)
        assertTrue(AccessManager.scopedGuidance(status).isNotBlank())
    }

    @Test
    fun settingsStorePersistsOnboardingAndAccessDefaults() {
        val prefs = context.getSharedPreferences("shrink_prefs", Context.MODE_PRIVATE)
        prefs.edit().clear().commit()
        val defaults = SettingsStore.load(context)
        assertFalse(defaults.onboardingDone)
        assertEquals("mediastore", defaults.outputMode)
        assertEquals(OutputLayoutMode.MIRROR, defaults.layoutMode)

        val saved = defaults.copy(
            onboardingDone = true,
            outputMode = "saf",
            safTreeUri = "content://tree/test",
            layoutMode = OutputLayoutMode.FLAT,
            layoutPhotoSubfolder = "PhotosX",
            layoutVideoSubfolder = "VideosX",
            layoutRules = listOf(LayoutRuleConfig(LayoutRuleMatch.FOLDER, "Pictures/Camera", "Camera")),
            defaultPhotoPolicy = FeaturePolicy.REMOVE,
            powerMode = 5,
            smartPhoto = false,
        )
        SettingsStore.save(context, saved)
        assertEquals(saved, SettingsStore.load(context))
    }
}
