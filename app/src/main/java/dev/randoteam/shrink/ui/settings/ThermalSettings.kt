package dev.randoteam.shrink.ui.settings

import android.content.Context
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.data.power.AndroidBatteryTemperatureSource
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun ThermalSettings(
    settings: AppSettings,
    onChange: (AppSettings) -> Unit,
    resumeTick: Int,
    context: Context = LocalContext.current,
) {
    val status = remember(settings.thermal, resumeTick) {
        runCatching { CoreBridge.thermalStatus(settings.thermal) }.getOrElse {
            CoreBridge.ThermalStatus(false, 0, it.message ?: AppText.str(R.string.l10n_0568))
        }
    }
    val reading = remember(resumeTick) { AndroidBatteryTemperatureSource(context).read() }
    ThermalSettingsContent(settings, status, reading, onChange)
}

@Composable
fun ThermalSettingsContent(
    settings: AppSettings,
    status: CoreBridge.ThermalStatus,
    reading: TemperatureReading,
    onChange: (AppSettings) -> Unit,
    modifier: Modifier = Modifier,
) {
    val thermal = settings.thermal
    val visual = status.resumeCelsius
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0569), style = MaterialTheme.typography.titleMedium)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0570), fontWeight = androidx.compose.ui.text.font.FontWeight.Medium, modifier = Modifier.weight(1f))
            Switch(
                checked = thermal.enabled,
                onCheckedChange = { onChange(settings.copy(thermal = thermal.copy(enabled = it))) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0571) },
            )
        }
        Text(AppText.str(R.string.l10n_0572, thermal.stopC), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = thermal.stopC.toFloat(),
            onValueChange = { onChange(settings.copy(thermal = thermal.copy(stopC = it.toInt().coerceIn(30, 50)))) },
            valueRange = 30f..50f, steps = 19, enabled = thermal.enabled,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0573, thermal.stopC) },
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0574), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Switch(
                checked = thermal.resumeOverride,
                onCheckedChange = { onChange(settings.copy(thermal = thermal.copy(resumeOverride = it))) },
                enabled = thermal.enabled,
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0574) },
            )
        }
        Text(AppText.str(R.string.l10n_0575, thermal.resumeC), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = thermal.resumeC.toFloat(),
            onValueChange = { onChange(settings.copy(thermal = thermal.copy(resumeC = it.toInt().coerceIn(30, 50)))) },
            valueRange = 30f..50f, steps = 19, enabled = thermal.enabled && thermal.resumeOverride,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0576, thermal.resumeC) },
        )
        when {
            !thermal.resumeOverride -> Text(
                AppText.str(R.string.l10n_0577, visual, thermal.stopC),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            !status.valid -> Text(
                AppText.str(R.string.l10n_0578, status.error ?: AppText.str(R.string.l10n_0595)),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodySmall,
            )
            else -> Text(AppText.str(R.string.l10n_0579, visual), style = MaterialTheme.typography.bodySmall)
        }
        when (reading) {
            is TemperatureReading.Available -> Text(
                AppText.str(R.string.l10n_0580, AndroidBatteryTemperatureSource.formatCelsius(reading.tenths)),
                style = MaterialTheme.typography.bodySmall,
            )
            is TemperatureReading.Unavailable -> Text(
                AppText.str(R.string.l10n_0581, reading.reason),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (thermal.enabled && !status.valid) {
            Text(AppText.str(R.string.l10n_0582), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        }
        Spacer(Modifier.height(4.dp))
    }
}
