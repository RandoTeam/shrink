package dev.randoteam.shrink.ui.settings

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.FlowDecision
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.data.power.AndroidBatteryTemperatureSource
import dev.randoteam.shrink.data.power.TemperatureReading
import dev.randoteam.shrink.data.soc.MemoryProbe
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun SocPanel(
    settings: AppSettings,
    onChange: (AppSettings) -> Unit,
    resumeTick: Int,
    context: Context = LocalContext.current,
) {
    val cores = remember { Runtime.getRuntime().availableProcessors().coerceAtLeast(1) }
    val soc = remember(resumeTick) { CoreBridge.resolveSoc() }
    val availRam = remember(resumeTick) { MemoryProbe.availableRamBytes(context) }
    val trim = remember(resumeTick) { MemoryProbe.rememberTrimLevel(context) }
    val reading = remember(resumeTick) { AndroidBatteryTemperatureSource(context).read() }
    val temp = (reading as? TemperatureReading.Available)?.tenths
    val flow = remember(settings, soc.profile, cores, availRam, temp, resumeTick) {
        CoreBridge.photoFlow(
            settings, cores, availRam, temp, 6, 12_000_000L, PhotoConfig(), soc.profile, false,
        )
    }
    SocPanelContent(settings, soc, flow, cores, availRam, trim, reading, onChange)
}

/** Панель SoC/RAM/топологии (шаг 38); FFI-вызовы вынесены в обёртку `SocPanel`. */
@Composable
fun SocPanelContent(
    settings: AppSettings,
    soc: CoreBridge.SocResolution,
    flow: FlowDecision,
    cores: Int,
    availRamBytes: Long?,
    trimLevel: Int,
    temperature: TemperatureReading,
    onChange: (AppSettings) -> Unit,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0545), style = MaterialTheme.typography.titleMedium)
        Text(AppText.str(R.string.l10n_0546, settings.powerMode, settings.powerTitle), style = MaterialTheme.typography.titleMedium)
        Slider(
            value = settings.powerMode.toFloat(),
            onValueChange = { onChange(settings.copy(powerMode = it.toInt().coerceIn(1, 5))) },
            valueRange = 1f..5f, steps = 3,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0547, settings.powerMode, settings.powerTitle) },
        )
        Text(AppText.str(R.string.l10n_0548), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        val recommended = soc.recommendedPowerMode
        val recommendedTitle = when (recommended) {
            1 -> AppText.str(R.string.l10n_0549)
            2 -> AppText.str(R.string.l10n_0550)
            4 -> AppText.str(R.string.l10n_0551)
            5 -> AppText.str(R.string.l10n_0552)
            else -> AppText.str(R.string.l10n_0553)
        }
        if (soc.error != null) {
            Text(AppText.str(R.string.l10n_0554, soc.error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        } else {
            Text(
                AppText.str(R.string.l10n_0555, soc.profileKey, soc.displayName, if (soc.isBigLittle) AppText.str(R.string.l10n_0592) else AppText.str(R.string.l10n_0593)),
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                AppText.str(R.string.l10n_0556, recommended, recommendedTitle, soc.maxPhotoWorkers),
                style = MaterialTheme.typography.bodyMedium,
            )
            if (recommended in 1..5) {
                OutlinedButton(onClick = { onChange(settings.copy(powerMode = recommended)) }, modifier = Modifier.fillMaxWidth()) {
                    Text(AppText.str(R.string.l10n_0557, recommended))
                }
            }
            Text(
                AppText.str(R.string.l10n_0558, cores, soc.onlineCores?.let { " (online: $it)" }.orEmpty()) +
                    AppText.str(R.string.l10n_0559, if (soc.maxFreqKhz.isEmpty()) AppText.str(R.string.l10n_0594) else soc.maxFreqKhz.joinToString("/")) +
                    AppText.str(R.string.l10n_0560, if (soc.capacities.isEmpty()) AppText.str(R.string.l10n_0594) else soc.capacities.joinToString("/")),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (soc.threadLevels.isNotEmpty()) {
                Text(
                    AppText.str(R.string.l10n_0561) + soc.threadLevels.joinToString(" · ") { level ->
                        AppText.str(R.string.l10n_0562, level.powerMode, level.threads, level.photoCores.joinToString(","), level.videoCores.joinToString(","))
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            soc.notes.forEach { note ->
                Text("sysfs: $note", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Text(AppText.str(R.string.l10n_0563), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(AppText.str(R.string.l10n_0564), fontWeight = androidx.compose.ui.text.font.FontWeight.Medium)
                Text(
                    AppText.str(R.string.l10n_0565, flow.workers, flow.threadsPerWorker, flow.cpuLimit, flow.ramLimit, flow.tempLimit, flow.socLimit, flow.queueLimit, flow.limiting, flow.reason),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Switch(
                checked = settings.smartPhoto,
                onCheckedChange = { onChange(settings.copy(smartPhoto = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0564) },
            )
        }
        Text(
            AppText.str(R.string.l10n_0566, availRamBytes?.let { formatBytes(it) } ?: AppText.str(R.string.l10n_0204), trimLevel) +
                when (temperature) {
                    is TemperatureReading.Available -> AndroidBatteryTemperatureSource.formatCelsius(temperature.tenths)
                    is TemperatureReading.Unavailable -> AppText.str(R.string.l10n_0567, temperature.reason)
                },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
