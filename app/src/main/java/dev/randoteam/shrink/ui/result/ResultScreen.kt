package dev.randoteam.shrink.ui.result

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import dev.randoteam.shrink.ConversionSnapshot
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Экран результата (шаги 42/44/45): факт vs прогноз, повторы, открыть/поделиться, сравнение, очистка. */
@Composable
fun ResultScreen(
    snapshot: ConversionSnapshot,
    estimates: CoreBridge.EstimateTotals? = null,
    onOpenLibrary: () -> Unit,
    onOpenPlan: () -> Unit,
    onOpenHistory: (() -> Unit)? = null,
    onCompare: ((mediaId: Long, entry: MediaEntry) -> Unit)? = null,
    onRetry: ((List<MediaEntry>) -> Unit)? = null,
    onCleanup: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var notice by remember { mutableStateOf<String?>(null) }
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        Text(if (snapshot.finished) AppText.str(R.string.l10n_0483) else AppText.str(R.string.l10n_0118), style = MaterialTheme.typography.titleLarge)
        if (!snapshot.finished) {
            Text(AppText.str(R.string.l10n_0484))
            Button(onClick = onOpenPlan) { Text(AppText.str(R.string.l10n_0284)) }
            return@Column
        }
        notice?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        ShrinkCard {
            StorageMetricRow(AppText.str(R.string.l10n_0185), "${snapshot.succeeded}")
            StorageMetricRow(AppText.str(R.string.l10n_0485), "${snapshot.failed}")
            StorageMetricRow(AppText.str(R.string.l10n_0187), "${snapshot.cancelled}")
            StorageMetricRow(AppText.str(R.string.l10n_0486), formatBytes(snapshot.beforeBytes))
            StorageMetricRow(AppText.str(R.string.l10n_0487), formatBytes(snapshot.savedBytes.coerceAtLeast(0)))
            val produced = snapshot.beforeBytes - snapshot.savedBytes
            StorageMetricRow(AppText.str(R.string.l10n_0488), formatBytes(produced.coerceAtLeast(0)))
            if (estimates != null) {
                if (estimates.error != null) {
                    Text(AppText.str(R.string.l10n_0489, estimates.error), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                } else {
                    StorageMetricRow(AppText.str(R.string.l10n_0387), "≈ ${formatBytes(estimates.expected)}")
                    StorageMetricRow(AppText.str(R.string.l10n_0490), "${formatBytes(estimates.low)} – ${formatBytes(estimates.high)}")
                    val within = produced >= estimates.low && produced <= estimates.high
                    Text(
                        if (within) AppText.str(R.string.l10n_0491)
                        else AppText.str(R.string.l10n_0492),
                        style = MaterialTheme.typography.bodySmall,
                        color = if (within) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error,
                    )
                }
            } else {
                Text(AppText.str(R.string.l10n_0493), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            StorageMetricRow(AppText.str(R.string.l10n_0494), snapshot.message)
        }

        val retryable = snapshot.items.filter { it.state == "failed" || it.state == "interrupted" || it.state == "cancelled" }.map { it.entry }
        if (onRetry != null && retryable.isNotEmpty()) {
            OutlinedButton(onClick = { onRetry(retryable) }, modifier = Modifier.fillMaxWidth()) {
                Text(AppText.str(R.string.l10n_0495, retryable.size))
            }
        }

        snapshot.items.forEach { item ->
            ShrinkCard {
                Text(
                    (if (item.state == "succeeded") "✓ " else if (item.state == "failed") "✕ " else "• ") + item.entry.name,
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    AppText.str(R.string.l10n_0496, item.state, item.percent, formatBytes(item.entry.sizeBytes)) +
                        if (item.state == "succeeded" && item.outputBytes > 0) " → ${formatBytes(item.outputBytes)}" else "",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                item.error?.let { Text(AppText.str(R.string.l10n_0497, it), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium) }
                item.outputUri?.let { uri ->
                    Text(AppText.str(R.string.l10n_0498, uri), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                        TextButton(onClick = { notice = openResult(context, uri, item.entry) }) { Text(AppText.str(R.string.l10n_0181)) }
                        TextButton(onClick = { notice = shareResult(context, uri, item.entry) }) { Text(AppText.str(R.string.l10n_0182)) }
                    }
                }
                if (item.state == "succeeded" && item.outputUri != null && onCompare != null) {
                    OutlinedButton(onClick = { onCompare(item.entry.id, item.entry) }, modifier = Modifier.fillMaxWidth()) {
                        Text(AppText.str(R.string.l10n_0499))
                    }
                }
            }
        }
        if (onCleanup != null && snapshot.succeeded > 0) {
            OutlinedButton(onClick = onCleanup, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0500)) }
        }
        Text(AppText.str(R.string.l10n_0501), style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
            Button(onClick = onOpenLibrary, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0462)) }
            OutlinedButton(onClick = onOpenPlan, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0463)) }
        }
        if (onOpenHistory != null) {
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            OutlinedButton(onClick = onOpenHistory, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0502)) }
        }
    }
}

private fun openResult(context: Context, uriString: String, entry: MediaEntry): String? = try {
    context.startActivity(
        Intent(Intent.ACTION_VIEW)
            .setDataAndType(Uri.parse(uriString), entry.mime.ifBlank { if (entry.kind == dev.randoteam.shrink.MediaKind.PHOTO) "image/*" else "video/*" })
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK),
    )
    null
} catch (e: Exception) {
    AppText.str(R.string.l10n_0195, e.message ?: AppText.str(R.string.l10n_0585))
}

private fun shareResult(context: Context, uriString: String, entry: MediaEntry): String? = try {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = entry.mime.ifBlank { if (entry.kind == dev.randoteam.shrink.MediaKind.PHOTO) "image/*" else "video/*" }
        putExtra(Intent.EXTRA_STREAM, Uri.parse(uriString))
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(send, AppText.str(R.string.l10n_0196)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    null
} catch (e: Exception) {
    AppText.str(R.string.l10n_0503, e.message ?: e.javaClass.simpleName)
}
