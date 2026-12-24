package dev.randoteam.shrink.ui.plan

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.TextButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R
import dev.randoteam.shrink.data.media.FeatureSummaryMapper

@Composable
fun FeaturePanel(
    summary: FeatureSummaryViewModel.Summary,
    selected: List<MediaEntry>,
    onPolicyChange: (String, FeaturePolicy) -> Unit,
    onRemoveBlocked: (Collection<String>) -> Unit,
    onExcludeBlockedFiles: (Set<Long>) -> Unit,
    probeDone: Int = 0,
    probeTotal: Int = 0,
    probeCancelled: Boolean = false,
    onCancelProbe: () -> Unit = {},
    onRetryProbe: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    var pendingRemoval by remember { mutableStateOf<Pair<String, List<Long>>?>(null) }
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
        Text(AppText.str(R.string.l10n_0396), style = MaterialTheme.typography.titleMedium)
        if (summary.loading) {
            Text(AppText.str(R.string.feature_probe_progress, probeDone, probeTotal))
            val fraction = if (probeTotal > 0) probeDone.toFloat() / probeTotal.toFloat() else 0f
            LinearProgressIndicator(
                progress = { fraction.coerceIn(0f, 1f) },
                modifier = Modifier.fillMaxWidth(),
            )
            TextButton(onClick = onCancelProbe) { Text(AppText.str(R.string.feature_probe_cancel)) }
        } else if (probeCancelled) {
            Text(AppText.str(R.string.feature_probe_cancelled), style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = onRetryProbe) { Text(AppText.str(R.string.feature_probe_retry)) }
        }
        FeatureCompatibilityBanner(
            summary = summary,
            onRemoveBlocked = onRemoveBlocked,
            onExcludeBlockedFiles = onExcludeBlockedFiles,
        )
        if (!summary.loading && summary.rows.isEmpty()) {
            Text(AppText.str(R.string.l10n_0398))
        }
        if (summary.rows.isNotEmpty()) {
            ShrinkCard {
                summary.rows.groupBy { it.kind }.forEach { (kind, rows) ->
                    Text(
                        if (kind == "photo") AppText.str(R.string.l10n_0243) else AppText.str(R.string.l10n_0244),
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    rows.forEach { row ->
                        FeatureRow(row = row, onToggle = { newPolicy ->
                            if (newPolicy == FeaturePolicy.REMOVE && row.policy == FeaturePolicy.PRESERVE) {
                                val ids = row.entry.affectedFileIds.mapNotNull { it.toLongOrNull() }
                                pendingRemoval = row.entry.feature to ids
                            } else {
                                onPolicyChange(row.entry.feature, newPolicy)
                            }
                        })
                    }
                }
            }
        }
    }
    pendingRemoval?.let { (feature, ids) ->
        val names = selected.filter { it.id in ids }.map { it.name }
            .ifEmpty { selected.filter { it.id in ids }.map { it.id.toString() } }
        val title = summary.rows.firstOrNull { it.entry.feature == feature }?.title
            ?: FeatureSummaryMapper.localizedTitle(feature, feature)
        AlertDialog(
            onDismissRequest = { pendingRemoval = null },
            title = { Text(AppText.str(R.string.l10n_0399)) },
            text = {
                Text(
                    AppText.str(R.string.l10n_0400, title, ids.size) +
                        if (names.isNotEmpty()) " (${names.take(3).joinToString(", ")}${if (names.size > 3) "…" else ""})" else "" +
                        AppText.str(R.string.l10n_0401),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    onPolicyChange(feature, FeaturePolicy.REMOVE)
                    pendingRemoval = null
                }) { Text(AppText.str(R.string.l10n_0287)) }
            },
            dismissButton = {
                TextButton(onClick = { pendingRemoval = null }) { Text(AppText.str(R.string.l10n_0166)) }
            },
        )
    }
}
