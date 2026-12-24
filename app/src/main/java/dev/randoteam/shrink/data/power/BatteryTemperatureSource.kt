package dev.randoteam.shrink.data.power

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Чтение температуры батареи (десятые °C) с честным `Unavailable` (шаг 37). */
sealed interface TemperatureReading {
    data class Available(val tenths: Int) : TemperatureReading
    data class Unavailable(val reason: String) : TemperatureReading
}

interface BatteryTemperatureSource {
    fun read(): TemperatureReading
}

/**
 * Android-источник: sticky `ACTION_BATTERY_CHANGED` → `BatteryManager.EXTRA_TEMPERATURE`
 * (десятые °C, допустимый диапазон 100..700). Публичного
 * `BatteryManager.BATTERY_PROPERTY_TEMPERATURE` в SDK нет (compileSdk 37), поэтому
 * свойство не используется и не подменяется выдуманным числом; при отсутствии
 * трансляции/поля возвращается `Unavailable(reason)`.
 */
class AndroidBatteryTemperatureSource(private val context: Context) : BatteryTemperatureSource {
    override fun read(): TemperatureReading {
        val sticky = try {
            context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (e: Exception) {
            return TemperatureReading.Unavailable(AppText.str(R.string.l10n_0092, e.message ?: e.javaClass.simpleName))
        }
        if (sticky == null) {
            return TemperatureReading.Unavailable(AppText.str(R.string.l10n_0093))
        }
        val extra = sticky.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, Int.MIN_VALUE)
        if (extra in VALID_TENTHS) return TemperatureReading.Available(extra)
        return TemperatureReading.Unavailable(
            if (extra == Int.MIN_VALUE) AppText.str(R.string.l10n_0094)
            else AppText.str(R.string.l10n_0095, extra),
        )
    }

    companion object {
        val VALID_TENTHS = 100..700
        fun formatCelsius(tenths: Int): String = "${tenths / 10}.${tenths % 10} °C"
    }
}
