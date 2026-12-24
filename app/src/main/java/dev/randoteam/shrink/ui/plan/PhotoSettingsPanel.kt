package dev.randoteam.shrink.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.randoteam.shrink.PhotoCodec
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun PhotoSettingsPanel(
    cfg: PhotoConfig,
    onChange: (PhotoConfig) -> Unit,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0243), style = MaterialTheme.typography.titleMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            PhotoCodec.entries.forEach { codec ->
                FilterChip(
                    selected = cfg.codec == codec,
                    onClick = { onChange(cfg.copy(codec = codec)) },
                    label = { Text(codec.title) },
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0419), modifier = Modifier.weight(1f))
            Switch(
                checked = cfg.lossless,
                enabled = cfg.codec != PhotoCodec.JPEG,
                onCheckedChange = { onChange(cfg.copy(lossless = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0420, cfg.codec.title) },
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0421), modifier = Modifier.weight(1f))
            Switch(
                checked = cfg.stripMetadata,
                onCheckedChange = { onChange(cfg.copy(stripMetadata = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0422) },
            )
        }
        Text(AppText.str(R.string.l10n_0423, cfg.quality), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = cfg.quality.toFloat(),
            onValueChange = { onChange(cfg.copy(quality = it.toInt().coerceIn(1, 100))) },
            valueRange = 1f..100f,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0424, cfg.quality) },
        )
        Text(AppText.str(R.string.l10n_0425, cfg.effort), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = cfg.effort.toFloat(),
            onValueChange = { onChange(cfg.copy(effort = it.toInt().coerceIn(1, 9))) },
            valueRange = 1f..9f, steps = 7,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0426, cfg.effort) },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
            OutlinedTextField(
                value = cfg.resizeW,
                onValueChange = { onChange(cfg.copy(resizeW = it.filter(Char::isDigit))) },
                label = { Text(AppText.str(R.string.l10n_0427)) },
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
            OutlinedTextField(
                value = cfg.resizeH,
                onValueChange = { onChange(cfg.copy(resizeH = it.filter(Char::isDigit))) },
                label = { Text(AppText.str(R.string.l10n_0428)) },
                modifier = Modifier.weight(1f),
                singleLine = true,
            )
        }
    }
}
