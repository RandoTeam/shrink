package dev.randoteam.shrink.ui.theme

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearOutSlowInEasing

/** Токены движения Material 3 Expressive (docs/design-system.md). */
object ShrinkMotion {
    const val FAST_MS = 150
    const val MEDIUM_MS = 250
    const val SLOW_MS = 400
    val Emphasized: Easing = CubicBezierEasing(0.2f, 0.0f, 0.0f, 1.0f)
    val Decelerated: Easing = LinearOutSlowInEasing
    val Standard: Easing = FastOutSlowInEasing

    /** Уважение системной настройки «уменьшить движение» (animator duration scale = 0). */
    fun reducedMotion(context: Context): Boolean = try {
        Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    } catch (_: Exception) {
        false
    }

    fun duration(context: Context, normalMs: Int): Int = if (reducedMotion(context)) 0 else normalMs
}
