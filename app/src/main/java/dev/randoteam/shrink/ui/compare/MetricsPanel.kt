package dev.randoteam.shrink.ui.compare

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

fun bitrateKbps(bytes: Long, durationMs: Long): Double? =
    if (durationMs > 0) (bytes.toDouble() * 8.0 / durationMs.toDouble()) else null

fun formatMetric(value: Double?, suffix: String, decimals: Int = 2): String {
    if (value == null) return AppText.str(R.string.l10n_0115)
    val formatted = String.format(java.util.Locale.ROOT, "%.${decimals}f", value)
    return if (suffix.isBlank()) formatted else "$formatted $suffix"
}

/** Панель метрик и размеров (шаг 44): метрики считаются Rust `compare_metrics` по запросу. */
@Composable
fun MetricsPanel(
    entry: MediaEntry,
    outputUri: String,
    outputBytes: Long,
    outputFormat: String,
    result: CoreBridge.MetricsResult?,
    loading: Boolean,
    error: String?,
    onRequestMetrics: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0116), style = MaterialTheme.typography.titleMedium)
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            StorageMetricRow(AppText.str(R.string.l10n_0117), "${formatBytes(entry.sizeBytes)} · ${entry.width}×${entry.height} · ${entry.format.ifEmpty { entry.mime }}")
            StorageMetricRow(AppText.str(R.string.l10n_0118), "${formatBytes(outputBytes)} · $outputFormat")
            val delta = entry.sizeBytes - outputBytes
            val ratio = if (entry.sizeBytes > 0) outputBytes.toDouble() / entry.sizeBytes.toDouble() else 0.0
            StorageMetricRow(
                AppText.str(R.string.l10n_0119),
                if (delta >= 0) AppText.str(R.string.l10n_0120, formatBytes(delta), String.format(java.util.Locale.ROOT, "%.1f", ratio * 100))
                else AppText.str(R.string.l10n_0121, formatBytes(-delta)),
            )
            if (entry.kind == dev.randoteam.shrink.MediaKind.VIDEO && entry.durationMs > 0) {
                val inKbps = bitrateKbps(entry.sizeBytes, entry.durationMs)
                val outKbps = bitrateKbps(outputBytes, entry.durationMs)
                StorageMetricRow(
                    AppText.str(R.string.l10n_0122),
                    AppText.str(R.string.l10n_0123, inKbps?.let { String.format(java.util.Locale.ROOT, "%.0f", it) } ?: "—", outKbps?.let { String.format(java.util.Locale.ROOT, "%.0f", it) } ?: "—", entry.durationMs / 1000),
                )
            }
            StorageMetricRow(AppText.str(R.string.l10n_0124), outputUri)
        }
        if (result != null) {
            if (result.error != null) {
                Text(AppText.str(R.string.l10n_0125, result.error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
            } else {
                Text(
                    AppText.str(R.string.l10n_0126, result.width, result.height, result.comparedPixels),
                    style = MaterialTheme.typography.labelLarge,
                )
                StorageMetricRow("PSNR", if (result.identical || result.psnrDb == null) AppText.str(R.string.l10n_0115) else formatMetric(result.psnrDb, AppText.str(R.string.l10n_0127)))
                StorageMetricRow("SSIM", formatMetric(result.ssim, "", 4))
                StorageMetricRow("Mean abs diff (RGB)", formatMetric(result.meanAbsDiff, "", 3))
                if (result.identical) Text(AppText.str(R.string.l10n_0128), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        } else if (error != null) {
            Text(AppText.str(R.string.l10n_0129, error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        } else {
            Text(
                AppText.str(R.string.l10n_0130),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Button(onClick = onRequestMetrics, enabled = !loading, modifier = Modifier.fillMaxWidth()) {
            Text(if (loading) AppText.str(R.string.l10n_0131) else if (result != null) AppText.str(R.string.l10n_0132) else AppText.str(R.string.l10n_0133))
        }
    }
}

