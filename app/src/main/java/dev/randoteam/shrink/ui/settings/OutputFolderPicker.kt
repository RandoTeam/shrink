package dev.randoteam.shrink.ui.settings

import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.data.output.OutputDestination
import dev.randoteam.shrink.data.output.SafSink
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Выбор папки назначения (шаг 33): MediaStore по умолчанию или persistable SAF-дерево. */
@Composable
fun OutputFolderPicker(
    settings: AppSettings,
    onSettingsChange: (AppSettings) -> Unit,
    context: Context = LocalContext.current,
    modifier: Modifier = Modifier,
) {
    var notice by remember { mutableStateOf<String?>(null) }
    var refresh by remember { mutableIntStateOf(0) }
    refresh
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
                val validation = SafSink.probeTree(context, uri)
                if (validation == null) {
                    notice = null
                    onSettingsChange(settings.copy(outputMode = OutputDestination.SAF, safTreeUri = uri.toString()))
                } else {
                    notice = AppText.str(R.string.l10n_0504, validation)
                }
            } catch (e: Exception) {
                notice = AppText.str(R.string.l10n_0505, e.message ?: e.javaClass.simpleName)
            }
        }
        refresh++
    }
    val error = remember(settings.outputMode, settings.safTreeUri, refresh) { OutputDestination.validate(context, settings) }
    ShrinkCard(modifier = modifier.fillMaxWidth()) {
        Text(AppText.str(R.string.l10n_0506), style = MaterialTheme.typography.titleMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
            FilterChip(
                selected = settings.outputMode == OutputDestination.MEDIASTORE,
                onClick = { onSettingsChange(settings.copy(outputMode = OutputDestination.MEDIASTORE)) },
                label = { Text("MediaStore") },
            )
            FilterChip(
                selected = settings.outputMode == OutputDestination.SAF,
                onClick = {
                    if (settings.safTreeUri == null) notice = AppText.str(R.string.l10n_0507)
                },
                label = { Text(AppText.str(R.string.l10n_0508)) },
            )
        }
        Text(OutputDestination.label(settings), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        error?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        notice?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
            Button(onClick = { launcher.launch(null) }, modifier = Modifier.weight(1f)) {
                Text(if (settings.safTreeUri == null) AppText.str(R.string.l10n_0339) else AppText.str(R.string.l10n_0509))
            }
            if (settings.outputMode == OutputDestination.SAF || settings.safTreeUri != null) {
                OutlinedButton(onClick = {
                    onSettingsChange(settings.copy(outputMode = OutputDestination.MEDIASTORE, safTreeUri = null))
                    notice = null
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0510)) }
            }
        }
        Text(
            AppText.str(R.string.l10n_0511),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
