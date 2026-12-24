package dev.randoteam.shrink

import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.app.PendingIntent
import androidx.test.core.app.ApplicationProvider
import dev.randoteam.shrink.service.ConversionNotifier
import dev.randoteam.shrink.service.ProgressAggregator
import dev.randoteam.shrink.service.ServiceQueue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.annotation.Config
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class ServiceProgressUnitTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun aggregatorWeightsFractionsAndNeverExceedsHundred() {
        val aggregator = ProgressAggregator()
        aggregator.reset(listOf(1L, 2L, 3L))
        assertEquals(0, aggregator.overall(false))
        aggregator.update(1L, "running", 0.5)
        assertEquals(16, aggregator.overall(false))
        aggregator.update(1L, "succeeded", 1.0)
        aggregator.update(2L, "running", 0.99)
        val partial = aggregator.overall(false)
        assertTrue(partial in 0..99)
        assertEquals(2, aggregator.activeWorkers() + 1)
        aggregator.update(2L, "failed", 1.0)
        aggregator.update(3L, "cancelled", 1.0)
        assertTrue(aggregator.allTerminal())
        assertEquals(100, aggregator.overall(finalized = true))
        // Некорректные значения не могут дать >100.
        aggregator.update(1L, "running", 50.0)
        assertTrue(aggregator.overall(false) in 0..99)
        val empty = ProgressAggregator()
        empty.reset(emptyList())
        assertEquals(0, empty.overall(false))
        assertEquals(100, empty.overall(true))
    }

    @Test
    fun serviceQueueIsFifoThreadSafeAndClearable() {
        val queue = ServiceQueue<String>()
        assertEquals(1, queue.add("a"))
        assertEquals(2, queue.add("b"))
        assertEquals("a", queue.poll())
        assertEquals(1, queue.size())
        assertEquals("b", queue.poll())
        assertNull(queue.poll())
        val threads = 4
        val perThread = 50
        val pool = Executors.newFixedThreadPool(threads)
        val latch = CountDownLatch(threads)
        repeat(threads) { t ->
            pool.submit {
                repeat(perThread) { i -> queue.add("$t-$i") }
                latch.countDown()
            }
        }
        assertTrue(latch.await(5, TimeUnit.SECONDS))
        pool.shutdownNow()
        assertEquals(threads * perThread, queue.size())
        val drained = mutableSetOf<String>()
        while (true) {
            val item = queue.poll() ?: break
            drained += item
        }
        assertEquals(threads * perThread, drained.size)
        queue.add("x")
        queue.clear()
        assertEquals(0, queue.size())
    }

    @Test
    fun notifierChannelIsSilentAndThrottleRespectsForce() {
        val notifier = ConversionNotifier(context)
        notifier.ensureChannel()
        val nm = context.getSystemService(NotificationManager::class.java)
        val channel = nm.getNotificationChannel(ConversionNotifier.CHANNEL_ID)
        assertNotNull(channel)
        assertEquals(NotificationManager.IMPORTANCE_LOW, channel.importance)
        assertNull(channel.sound)
        assertFalse(channel.shouldVibrate())

        notifier.resetThrottle()
        assertTrue(notifier.shouldEmit(1000L, force = false))
        assertFalse(notifier.shouldEmit(1200L, force = false))
        assertTrue(notifier.shouldEmit(1500L, force = false))
        notifier.resetThrottle()
        assertTrue(notifier.shouldEmit(1600L, force = true))

        fun pending(action: String): PendingIntent = PendingIntent.getService(
            context, action.hashCode(),
            Intent(context, ConversionService::class.java).setAction(action),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val content = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val paused = notifier.buildProgressNotification(45, "Конвертация 1 из 2", "Пауза · 45%", true, content, pending("PAUSE"), pending("RESUME"), pending("CANCEL"))
        assertEquals(2, paused.actions.size)
        assertEquals("Продолжить", paused.actions[0].title)
        assertEquals("Отмена", paused.actions[1].title)
        assertEquals(100, paused.extras.getInt(android.app.Notification.EXTRA_PROGRESS_MAX))
        assertEquals(45, paused.extras.getInt(android.app.Notification.EXTRA_PROGRESS))
        assertTrue(paused.flags and android.app.Notification.FLAG_ONGOING_EVENT != 0)

        val running = notifier.buildProgressNotification(10, "t", "x", false, content, pending("PAUSE"), pending("RESUME"), pending("CANCEL"))
        assertEquals("Пауза", running.actions[0].title)
        val final = notifier.buildFinalNotification(100, "Конвертация завершена", "Готово: 2 файл(ов)", content)
        assertTrue(final.flags and android.app.Notification.FLAG_ONGOING_EVENT == 0)
        notifier.notifyFinal(final)
    }
}
