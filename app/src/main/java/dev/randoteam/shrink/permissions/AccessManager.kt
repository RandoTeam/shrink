package dev.randoteam.shrink.permissions

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Environment
import android.os.PowerManager
import android.provider.Settings
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Единая точка проверки статусов доступов и запуска системных экранов (шаги 27/32).
 * Все запросы инициируются только явным нажатием в UI; статусы перепроверяются при ON_RESUME.
 */
object AccessManager {
    const val MEDIA_PERMISSIONS_REQUEST_KEY = "media"

    data class Status(
        val allFiles: Boolean,
        val notificationsGranted: Boolean,
        val batteryOptimizationIgnored: Boolean,
        val readImages: Boolean,
        val readVideo: Boolean,
        val userSelectedVisual: Boolean,
    ) {
        val scopedFallback: Boolean get() = !allFiles && (readImages || readVideo || userSelectedVisual)
        val fullAccessOrScoped: Boolean get() = allFiles || scopedFallback
    }

    enum class AccessCardState { GRANTED, NOT_GRANTED, UNAVAILABLE }

    fun status(context: Context): Status {
        val allFiles = try {
            Environment.isExternalStorageManager()
        } catch (_: Throwable) {
            false
        }
        // minSdk 34: POST_NOTIFICATIONS всегда runtime-разрешение (API 33+).
        val notif = context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        val batteryIgnored = try {
            val pm = context.getSystemService(Context.POWER_SERVICE) as PowerManager
            pm.isIgnoringBatteryOptimizations(context.packageName)
        } catch (_: Throwable) {
            false
        }
        return Status(
            allFiles = allFiles,
            notificationsGranted = notif,
            batteryOptimizationIgnored = batteryIgnored,
            readImages = context.checkSelfPermission(Manifest.permission.READ_MEDIA_IMAGES) == PackageManager.PERMISSION_GRANTED,
            readVideo = context.checkSelfPermission(Manifest.permission.READ_MEDIA_VIDEO) == PackageManager.PERMISSION_GRANTED,
            userSelectedVisual = context.checkSelfPermission(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) == PackageManager.PERMISSION_GRANTED,
        )
    }

    fun allFilesIntent(context: Context): Intent =
        Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun allFilesFallbackIntent(): Intent =
        Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** Открывает системный экран all-files access; возвращает false, если оба экрана недоступны. */
    fun startAllFilesSettings(context: Context): Boolean =
        startFirst(context, allFilesIntent(context), allFilesFallbackIntent())

    @Suppress("BatteryLife") // GitHub-дистрибуция (не Play): запрос только по явному нажатию в UI
    fun batteryIntent(context: Context): Intent =
        Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun batteryFallbackIntent(): Intent =
        Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun startBatterySettings(context: Context): Boolean =
        startFirst(context, batteryIntent(context), batteryFallbackIntent())

    fun appDetailsIntent(context: Context): Intent =
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun startAppDetails(context: Context): Boolean = startFirst(context, appDetailsIntent(context))

    fun notificationsSettingsIntent(context: Context): Intent =
        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun startNotificationSettings(context: Context): Boolean = startFirst(context, notificationsSettingsIntent(context))

    private fun startFirst(context: Context, vararg intents: Intent): Boolean {
        for (intent in intents) {
            try {
                context.startActivity(intent)
                return true
            } catch (_: ActivityNotFoundException) {
                // пробуем следующий fallback
            } catch (_: SecurityException) {
                // пробуем следующий fallback
            }
        }
        return false
    }

    /** Подсказка для экрана доступа: при отказе — scoped-режим, а не тупик. */
    fun scopedGuidance(status: Status): String = when {
        status.allFiles -> AppText.str(R.string.access_guidance_all_files)
        status.scopedFallback -> AppText.str(R.string.access_guidance_scoped)
        else -> AppText.str(R.string.access_guidance_restricted)
    }

    /** Какие из запрошенных разрешений реально выданы (чистая функция для тестов). */
    fun grantedMedia(images: Boolean, video: Boolean, userSelected: Boolean): Set<String> = buildSet {
        if (images) add(Manifest.permission.READ_MEDIA_IMAGES)
        if (video) add(Manifest.permission.READ_MEDIA_VIDEO)
        if (userSelected) add(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
    }
}
