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
import dev.randoteam.shrink.AudioCodec
import dev.randoteam.shrink.VideoConfig
import dev.randoteam.shrink.VideoContainer
import dev.randoteam.shrink.VideoEncoder
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun VideoSettingsPanel(
    cfg: VideoConfig,
    onChange: (VideoConfig) -> Unit,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0244), style = MaterialTheme.typography.titleMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            VideoEncoder.entries.forEach { encoder ->
                FilterChip(
                    selected = cfg.encoder == encoder,
                    onClick = { onChange(cfg.copy(encoder = encoder)) },
                    label = { Text(encoder.title) },
                )
            }
            VideoContainer.entries.forEach { container ->
                FilterChip(
                    selected = cfg.container == container,
                    onClick = { onChange(cfg.copy(container = container)) },
                    label = { Text(container.title) },
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0438), modifier = Modifier.weight(1f))
            Switch(
                checked = cfg.tenBit,
                onCheckedChange = { onChange(cfg.copy(tenBit = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0439) },
            )
            Text("deband", modifier = Modifier.weight(1f))
            Switch(
                checked = cfg.deband,
                onCheckedChange = { onChange(cfg.copy(deband = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0440) },
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0441), modifier = Modifier.weight(1f))
            Switch(
                checked = cfg.useBitrate,
                onCheckedChange = { onChange(cfg.copy(useBitrate = it)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0442) },
            )
        }
        if (cfg.useBitrate) {
            OutlinedTextField(
                value = cfg.bitrateKbps.toString(),
                onValueChange = { value ->
                    val kbps = value.filter(Char::isDigit).toIntOrNull()
                    if (kbps != null) onChange(cfg.copy(bitrateKbps = kbps.coerceIn(100, 100_000)))
                },
                label = { Text(AppText.str(R.string.l10n_0443)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Text(AppText.str(R.string.l10n_0444), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            Text("CRF: ${cfg.crf} · preset: ${cfg.preset}", style = MaterialTheme.typography.labelLarge)
            Slider(
                value = cfg.crf.toFloat(),
                onValueChange = { onChange(cfg.copy(crf = it.toInt().coerceIn(0, 63))) },
                valueRange = 0f..63f,
                modifier = Modifier.semantics { contentDescription = "CRF ${cfg.crf}" },
            )
        }
        Slider(
            value = cfg.preset.toFloat(),
            onValueChange = { onChange(cfg.copy(preset = it.toInt().coerceIn(0, 13))) },
            valueRange = 0f..13f, steps = 12,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0445, cfg.preset) },
        )
        Text(AppText.str(R.string.l10n_0446, cfg.filmGrain), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = cfg.filmGrain.toFloat(),
            onValueChange = { onChange(cfg.copy(filmGrain = it.toInt().coerceIn(0, 100))) },
            valueRange = 0f..50f,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0447, cfg.filmGrain) },
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(AppText.str(R.string.l10n_0448), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Switch(
                checked = cfg.filmGrainDenoise,
                onCheckedChange = { onChange(cfg.copy(filmGrainDenoise = it)) },
            )
        }
        Text(AppText.str(R.string.l10n_0449, cfg.denoise, cfg.sharpen), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = cfg.denoise.toFloat(),
            onValueChange = { onChange(cfg.copy(denoise = it.toInt().coerceIn(0, 3))) },
            valueRange = 0f..3f, steps = 2,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0450, cfg.denoise) },
        )
        Slider(
            value = cfg.sharpen.toFloat(),
            onValueChange = { onChange(cfg.copy(sharpen = it.toInt().coerceIn(0, 3))) },
            valueRange = 0f..3f, steps = 2,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0451, cfg.sharpen) },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            AudioCodec.entries.forEach { audio ->
                FilterChip(
                    selected = cfg.audio == audio,
                    onClick = { onChange(cfg.copy(audio = audio)) },
                    label = { Text(audio.title) },
                )
            }
        }
        if (cfg.audio != AudioCodec.COPY) {
            OutlinedTextField(
                value = cfg.audioKbps.toString(),
                onValueChange = { value ->
                    val kbps = value.filter(Char::isDigit).toIntOrNull()
                    if (kbps != null) onChange(cfg.copy(audioKbps = kbps.coerceIn(32, 512)))
                },
                label = { Text(AppText.str(R.string.l10n_0452)) },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
        }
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
