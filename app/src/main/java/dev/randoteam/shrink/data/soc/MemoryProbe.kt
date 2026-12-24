package dev.randoteam.shrink.data.soc

import android.app.ActivityManager
import android.content.Context

/** Память для `compute_photo_flow`: ActivityManager.MemoryInfo + отметка onTrimMemory (шаг 38). */
object MemoryProbe {
    @Volatile var lastTrimLevel: Int = 0
        private set

    fun noteTrim(level: Int) {
        lastTrimLevel = level
    }

    fun rememberTrimLevel(context: Context): Int {
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
        val info = ActivityManager.MemoryInfo()
        try {
            am?.getMemoryInfo(info)
        } catch (_: Exception) {
            return 0
        }
        return if (info.lowMemory) maxOf(lastTrimLevel, 10) else lastTrimLevel
    }

    /** Доступная RAM в байтах; `null` — честно недоступно (Rust получит None → ram_insufficient). */
    fun availableRamBytes(context: Context): Long? = try {
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager ?: return null
        val info = ActivityManager.MemoryInfo()
        am.getMemoryInfo(info)
        if (info.availMem > 0) info.availMem else null
    } catch (_: Exception) {
        null
    }
}
