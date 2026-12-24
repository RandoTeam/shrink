package dev.randoteam.shrink.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Уведомления FGS (шаг 39): тихий канал без звука/вибрации, прогресс setProgress,
 * throttle 500 мс (изменения паузы/итога — force), действия Пауза/Продолжить/Отмена, итог.
 */
class ConversionNotifier(private val context: Context) {
    private var lastNotifyAt = 0L

    fun ensureChannel() {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        val channel = NotificationChannel(CHANNEL_ID, AppText.str(R.string.notif_channel_name), NotificationManager.IMPORTANCE_LOW).apply {
            description = AppText.str(R.string.notif_channel_description)
            setSound(null, null)
            enableVibration(false)
            setShowBadge(false)
        }
        nm.createNotificationChannel(channel)
    }

    fun resetThrottle() {
        lastNotifyAt = 0L
    }

    fun shouldEmit(nowMs: Long, force: Boolean): Boolean {
        if (force) {
            lastNotifyAt = nowMs
            return true
        }
        if (nowMs - lastNotifyAt < THROTTLE_MS) return false
        lastNotifyAt = nowMs
        return true
    }

    fun buildProgressNotification(
        percent: Int,
        title: String,
        text: String,
        paused: Boolean,
        contentIntent: PendingIntent,
        pauseIntent: PendingIntent,
        resumeIntent: PendingIntent,
        cancelIntent: PendingIntent,
    ): Notification {
        val clamped = percent.coerceIn(0, 100)
        val action = if (paused) {
            Notification.Action.Builder(null, AppText.str(R.string.notif_action_resume), resumeIntent).build()
        } else {
            Notification.Action.Builder(null, AppText.str(R.string.notif_action_pause), pauseIntent).build()
        }
        return Notification.Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_shrink)
            .setContentTitle(title)
            .setContentText(text)
            .setProgress(100, clamped, false)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setDefaults(0)
            .setContentIntent(contentIntent)
            .addAction(action)
            .addAction(Notification.Action.Builder(null, AppText.str(R.string.notif_action_cancel), cancelIntent).build())
            .build()
    }

    fun buildFinalNotification(
        percent: Int,
        title: String,
        text: String,
        contentIntent: PendingIntent,
    ): Notification = Notification.Builder(context, CHANNEL_ID)
        .setSmallIcon(R.drawable.ic_shrink)
        .setContentTitle(title)
        .setContentText(text)
        .setProgress(100, percent.coerceIn(0, 100), false)
        .setOngoing(false)
        .setAutoCancel(true)
        .setContentIntent(contentIntent)
        .build()

    fun notifyProgress(notification: Notification) {
        context.getSystemService(NotificationManager::class.java)?.notify(PROGRESS_ID, notification)
    }

    fun notifyFinal(notification: Notification) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        nm.cancel(PROGRESS_ID)
        nm.notify(FINAL_ID, notification)
    }

    fun cancelProgress() {
        context.getSystemService(NotificationManager::class.java)?.cancel(PROGRESS_ID)
    }

    companion object {
        const val CHANNEL_ID = "conversion_progress"
        const val PROGRESS_ID = 1001
        const val FINAL_ID = 1002
        const val THROTTLE_MS = 500L
    }
}
