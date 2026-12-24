package dev.randoteam.shrink

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Instrumented проверка FGS-уведомлений (шаг 39/49): реальный сервис, тихий канал, прогресс/действия/итог. */
@RunWith(AndroidJUnit4::class)
class NotificationInstrumentedTest {
    private val ctx = E2ETestSupport.context()

    @Test
    fun activeProgressAndFinalNotificationsAppearForRealService() {
        val scenario = E2ETestSupport.startScenario()
        E2ETestSupport.grantNotifications(ctx)
        assertEquals(
            "POST_NOTIFICATIONS должен быть выдан для проверки уведомлений",
            PackageManager.PERMISSION_GRANTED,
            ctx.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS),
        )
        val nm = ctx.getSystemService(NotificationManager::class.java)
        val stamp = System.nanoTime() % 1_000_000
        val input = E2ETestSupport.stage("tiny-video.mp4", "e2e-$stamp-notif.mp4", 910000L + (stamp % 10000), MediaKind.VIDEO, "Movies/E2E", "E2E", 32, 24, 600, "video/mp4", "mp4")
        val outputs = mutableListOf<String?>()
        val plan = ConversionPlan(
            entries = listOf(input.entry), photo = PhotoConfig(), video = E2ETestSupport.tinyVideoConfig().copy(tenBit = false, filmGrain = 0, deband = false),
            settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig()), featurePolicies = emptyMap(),
        )
        try {
            nm.cancel(ConversionService.NOTIF_ID)
            nm.cancel(ConversionService.FINAL_ID)
            E2ETestSupport.startPlan(ctx, plan)
            var channel = nm.getNotificationChannel(ConversionService.CHANNEL_ID)
            E2ETestSupport.waitUntil(5_000, "канал уведомлений не создан сервисом") {
                channel = nm.getNotificationChannel(ConversionService.CHANNEL_ID)
                channel != null
            }
            assertNotNull("канал уведомлений не создан", channel)
            assertEquals(NotificationManager.IMPORTANCE_LOW, channel!!.importance)
            assertEquals(null, channel.sound)
            assertTrue(!channel.shouldVibrate())
            var progressNotification: Notification? = null
            E2ETestSupport.waitUntil(20_000, "прогресс-уведомление FGS не появилось") {
                val active = nm.activeNotifications
                val status = active.firstOrNull { it.id == ConversionService.NOTIF_ID }
                if (status != null) {
                    progressNotification = status.notification
                    true
                } else {
                    E2ETestSupport.snapshot().finished
                }
            }
            val progress = progressNotification
            assertNotNull("прогресс-уведомление было снято до проверки (слишком быстрое задание?)", progress)
            assertTrue("title=${progress!!.extras.getCharSequence(Notification.EXTRA_TITLE)}", progress.extras.getCharSequence(Notification.EXTRA_TITLE)!!.contains(AppText.str(R.string.l10n_0009).substringBefore("%")))
            assertEquals("ожидались 2 действия Пауза/Отмена", 2, progress.actions.size)
            assertEquals(AppText.str(R.string.notif_action_pause), progress.actions[0].title)
            assertEquals(AppText.str(R.string.notif_action_cancel), progress.actions[1].title)
            assertEquals(100, progress.extras.getInt(Notification.EXTRA_PROGRESS_MAX))
            assertTrue(progress.extras.getInt(Notification.EXTRA_PROGRESS) in 0..100)
            assertTrue(progress.flags and Notification.FLAG_ONGOING_EVENT != 0)

            val final = E2ETestSupport.waitFinished(ctx, 120_000)
            assertEquals(E2ETestSupport.describe(final), 1, final.succeeded)
            outputs += final.items.map { it.outputUri }
            var finalNotification: Notification? = null
            E2ETestSupport.waitUntil(8_000, "итоговое уведомление не появилось") {
                val status = nm.activeNotifications.firstOrNull { it.id == ConversionService.FINAL_ID }
                if (status != null) {
                    finalNotification = status.notification
                    true
                } else false
            }
            val done = finalNotification
            assertNotNull(done)
            assertTrue("итоговый заголовок: ${done!!.extras.getCharSequence(Notification.EXTRA_TITLE)}",
                done.extras.getCharSequence(Notification.EXTRA_TITLE)!!.contains(AppText.str(R.string.l10n_0041)))
            assertEquals(0, done.flags and Notification.FLAG_ONGOING_EVENT)
            assertTrue(done.flags and Notification.FLAG_AUTO_CANCEL != 0)
            assertTrue(nm.activeNotifications.none { it.id == ConversionService.NOTIF_ID })
            nm.cancel(ConversionService.FINAL_ID)
        } finally {
            nm.cancel(ConversionService.NOTIF_ID)
            nm.cancel(ConversionService.FINAL_ID)
            E2ETestSupport.cleanup(listOf(input), outputs, scenario)
        }
    }
}
