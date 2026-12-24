package dev.randoteam.shrink.ui.plan

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun FeatureRow(
    row: FeatureSummaryViewModel.Row,
    onToggle: (FeaturePolicy) -> Unit,
    modifier: Modifier = Modifier,
) {
    val entry = row.entry
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(modifier = Modifier.weight(1f)) {
            Text(AppText.str(R.string.l10n_0402, row.title, entry.present, entry.total), style = MaterialTheme.typography.bodyMedium)
            Text(
                row.statusText,
                style = MaterialTheme.typography.labelMedium,
                color = if (row.blocked) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(
            checked = row.switchChecked,
            enabled = row.switchEnabled,
            onCheckedChange = { checked ->
                onToggle(if (checked) FeaturePolicy.PRESERVE else FeaturePolicy.REMOVE)
            },
            modifier = Modifier.semantics {
                contentDescription = AppText.str(R.string.l10n_0403, row.title, entry.present, entry.total) +
                    (if (row.switchChecked) AppText.str(R.string.l10n_0404) else if (row.switchEnabled) AppText.str(R.string.l10n_0405) else AppText.str(R.string.l10n_0406))
            },
        )
    }
}
