package dev.randoteam.shrink.data.power

import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.ThermalConfig
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Связка источника температуры с температурной политикой Rust (шаг 37):
 * пороги/гистерезис и пауза считаются в `shrink-ffi`, Kotlin только передаёт чтение.
 */
class ThermalController {
    var lastNote: String? = null
        private set

    fun reset(config: ThermalConfig): CoreBridge.ThermalStatus {
        val status = CoreBridge.resetThermalPolicy(config)
        lastNote = status.error
        return status
    }

    fun status(config: ThermalConfig): CoreBridge.ThermalStatus = CoreBridge.thermalStatus(config)

    /** Возвращает событие Rust или null, если политика выключена/датчик недоступен (причина в `lastNote`). */
    fun evaluate(reading: TemperatureReading, config: ThermalConfig): CoreBridge.ThermalEventResult? {
        if (!config.enabled) {
            lastNote = null
            return null
        }
        return when (reading) {
            is TemperatureReading.Unavailable -> {
                lastNote = AppText.str(R.string.l10n_0024, reading.reason)
                null
            }
            is TemperatureReading.Available -> {
                val result = CoreBridge.thermalEvent(reading.tenths)
                lastNote = result.error
                result
            }
        }
    }
}
