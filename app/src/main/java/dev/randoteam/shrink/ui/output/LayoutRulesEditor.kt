package dev.randoteam.shrink.ui.output

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.LayoutRuleConfig
import dev.randoteam.shrink.LayoutRuleMatch
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Редактор пользовательских правил раскладки (шаг 34); приоритет и уникализацию применяет Rust. */
@Composable
fun LayoutRulesEditor(
    rules: List<LayoutRuleConfig>,
    selected: List<MediaEntry>,
    onChange: (List<LayoutRuleConfig>) -> Unit,
    modifier: Modifier = Modifier,
) {
    var match by remember { mutableStateOf(LayoutRuleMatch.FOLDER) }
    var key by remember { mutableStateOf("") }
    var subfolder by remember { mutableStateOf("") }
    var validation by remember { mutableStateOf<String?>(null) }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
        Text(AppText.str(R.string.l10n_0372), style = MaterialTheme.typography.titleSmall)
        Text(
            AppText.str(R.string.l10n_0373),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        rules.forEachIndexed { index, rule ->
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    AppText.str(R.string.l10n_0374, rule.match.title, rule.key.ifEmpty { "*" }, rule.subfolder.ifEmpty { AppText.str(R.string.l10n_0586) }),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { onChange(rules.filterIndexed { i, _ -> i != index }) }) { Text(AppText.str(R.string.l10n_0375)) }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            LayoutRuleMatch.entries.forEach { item ->
                FilterChip(
                    selected = match == item,
                    onClick = { match = item },
                    label = { Text(item.title) },
                )
            }
        }
        val keyLabel = when (match) {
            LayoutRuleMatch.FILE -> AppText.str(R.string.l10n_0376) + selected.firstOrNull()?.let { AppText.str(R.string.l10n_0377, it.id) }.orEmpty()
            LayoutRuleMatch.FOLDER -> AppText.str(R.string.l10n_0378)
            LayoutRuleMatch.MEDIA_TYPE -> AppText.str(R.string.l10n_0379)
        }
        OutlinedTextField(
            value = key,
            onValueChange = { value ->
                key = if (match == LayoutRuleMatch.MEDIA_TYPE) {
                    when {
                        "video".startsWith(value.lowercase()) && value.isNotEmpty() -> value.lowercase()
                        value.lowercase().startsWith("photo") -> "photo"
                        value.isBlank() -> ""
                        else -> value
                    }
                } else value
            },
            label = { Text(keyLabel) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = subfolder,
            onValueChange = { subfolder = it },
            label = { Text(AppText.str(R.string.l10n_0380)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        validation?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        OutlinedButton(onClick = {
            val trimmedKey = key.trim()
            val trimmedSub = subfolder.trim().trim('/')
            validation = when {
                match == LayoutRuleMatch.MEDIA_TYPE && trimmedKey != "photo" && trimmedKey != "video" ->
                    AppText.str(R.string.l10n_0381)
                match != LayoutRuleMatch.MEDIA_TYPE && trimmedKey.isEmpty() -> AppText.str(R.string.l10n_0382)
                else -> null
            }
            if (validation == null) {
                onChange(rules + LayoutRuleConfig(match, trimmedKey, trimmedSub))
                key = ""
                subfolder = ""
            }
        }) { Text(AppText.str(R.string.l10n_0383)) }
    }
}
