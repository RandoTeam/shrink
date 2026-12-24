package dev.randoteam.shrink.ui.theme

import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

// Брендовая палитра «графит + изумруд сжатия» (docs/design-system.md).
private val Emerald = Color(0xFF00735A) // darker emerald: WCAG AA ≥4.5:1 with white
private val EmeraldLight = Color(0xFF4EDEAE)
private val Graphite = Color(0xFF1E242A)
private val GraphiteSurface = Color(0xFF252C33)
private val Mist = Color(0xFFF4F7F6)
private val Ink = Color(0xFF121619)

val ShrinkLightColorScheme = lightColorScheme(
    primary = Emerald,
    onPrimary = Color.White,
    secondary = Color(0xFF3F6F7A),
    tertiary = Color(0xFF7A6A2F),
    background = Mist,
    surface = Color.White,
    surfaceContainer = Color(0xFFE8EEEC),
    onSurface = Ink,
    onSurfaceVariant = Color(0xFF47545A),
    outline = Color(0xFF8B9997),
    error = Color(0xFFB3261E),
)

val ShrinkDarkColorScheme = darkColorScheme(
    primary = EmeraldLight,
    onPrimary = Graphite,
    secondary = Color(0xFF9CCFD8),
    tertiary = Color(0xFFD9C77A),
    background = Ink,
    surface = Graphite,
    surfaceContainer = GraphiteSurface,
    onSurface = Color(0xFFE4ECEA),
    onSurfaceVariant = Color(0xFFB7C6C4),
    outline = Color(0xFF7E8D8B),
    error = Color(0xFFF2B8B5),
)
