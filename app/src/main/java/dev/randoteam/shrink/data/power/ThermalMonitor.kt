package dev.randoteam.shrink.data.power

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Приёмник батареи в FGS + периодический опрос не реже чем раз в 5 секунд (шаг 37).
 * Регистрируется только на время задания, снимается в `stop()`; радио- и сетевых вызовов нет.
 */
class ThermalMonitor(
    private val context: Context,
    private val source: BatteryTemperatureSource = AndroidBatteryTemperatureSource(context),
    private val pollIntervalMs: Long = 2_000L,
    private val onReading: (TemperatureReading) -> Unit = {},
) {
    @Volatile var latest: TemperatureReading = TemperatureReading.Unavailable(AppText.str(R.string.l10n_0096))
        private set

    @Volatile private var running = false
    private var registered = false
    private var poller: Thread? = null
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            val raw = intent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE) ?: Int.MIN_VALUE
            if (raw in AndroidBatteryTemperatureSource.VALID_TENTHS) {
                publish(TemperatureReading.Available(raw))
            } else {
                pollOnce()
            }
        }
    }

    val effectivePollIntervalMs: Long get() = pollIntervalMs.coerceIn(100L, MAX_POLL_MS)

    @Synchronized
    fun start() {
        if (running) return
        running = true
        try {
            context.registerReceiver(receiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED), Context.RECEIVER_NOT_EXPORTED)
            registered = true
        } catch (_: SecurityException) {
            registered = false
        } catch (_: Exception) {
            registered = false
        }
        pollOnce()
        poller = Thread({
            while (running) {
                try {
                    Thread.sleep(effectivePollIntervalMs)
                } catch (_: InterruptedException) {
                    break
                }
                if (!running) break
                pollOnce()
            }
        }, "shrink-thermal-monitor").also {
            it.isDaemon = true
            it.start()
        }
    }

    @Synchronized
    fun stop() {
        running = false
        poller?.interrupt()
        poller = null
        if (registered) {
            try {
                context.unregisterReceiver(receiver)
            } catch (_: Exception) {
            }
            registered = false
        }
    }

    fun pollOnce() {
        val reading = try {
            source.read()
        } catch (e: Exception) {
            TemperatureReading.Unavailable(AppText.str(R.string.l10n_0097, e.message ?: e.javaClass.simpleName))
        }
        publish(reading)
    }

    private fun publish(reading: TemperatureReading) {
        latest = reading
        onReading(reading)
    }

    companion object {
        const val MAX_POLL_MS = 5_000L
    }
}
