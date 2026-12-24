package dev.randoteam.shrink.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.SelectionStats
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun SelectionBar(
    selectedCount: Int,
    selectedBytes: Long,
    onOpenBasket: () -> Unit,
    onOpenPlan: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        color = MaterialTheme.colorScheme.surfaceContainer,
        tonalElevation = 2.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(ShrinkSpacing.xs),
            horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                AppText.str(R.string.l10n_0281, selectedCount, formatBytes(selectedBytes)),
                style = MaterialTheme.typography.labelLarge,
                modifier = Modifier.weight(1f).semantics { contentDescription = AppText.str(R.string.l10n_0282, selectedCount, formatBytes(selectedBytes)) },
            )
            if (selectedCount > 0) {
                OutlinedButton(onClick = onOpenBasket) { Text(AppText.str(R.string.l10n_0283)) }
            }
            Button(onClick = onOpenPlan, enabled = selectedCount > 0) { Text(AppText.str(R.string.l10n_0284)) }
        }
    }
}

