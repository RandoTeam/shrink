package dev.randoteam.shrink.ui.result

import android.app.Activity
import android.content.Context
import android.content.IntentSender
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.ConversionSnapshot
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.data.cleanup.CleanupOutcome
import dev.randoteam.shrink.data.cleanup.CleanupPlan
import dev.randoteam.shrink.data.cleanup.CleanupScope
import dev.randoteam.shrink.data.cleanup.CleanupSelection
import dev.randoteam.shrink.data.cleanup.CleanupTarget
import dev.randoteam.shrink.data.cleanup.DeleteRequestFlow
import dev.randoteam.shrink.data.cleanup.MediaStoreTrash
import dev.randoteam.shrink.data.cleanup.SourceCleanup
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

private data class PendingTrash(
    val directDeletedIds: Set<Long>,
    val directCompanions: Int,
    val directFailures: List<String>,
    val mediaTargets: List<CleanupTarget>,
    val skippedReasons: List<String>,
)

/** Диалог безопасного удаления исходников (шаг 43): по умолчанию ничего не выбрано/не подтверждено. */
@Composable
fun CleanupDialog(
    snapshot: ConversionSnapshot,
    allEntries: List<MediaEntry>,
    onCompleted: (CleanupOutcome) -> Unit,
    onDismiss: () -> Unit,
) {
    val ctx = LocalContext.current
    var selection by remember { mutableStateOf(CleanupSelection()) }
    var refresh by remember { mutableIntStateOf(0) }
    var pendingTrash by remember { mutableStateOf<PendingTrash?>(null) }
    var failureNotice by remember { mutableStateOf<String?>(null) }
    refresh
    val plan = remember(snapshot, allEntries, selection, refresh) {
        SourceCleanup.buildPlan(
            snapshot = snapshot,
            allMedia = allEntries,
            selection = selection,
            outputExists = { uri -> DeleteRequestFlow.outputReadable(ctx, uri) },
            sourceExists = { entry -> DeleteRequestFlow.sourceExists(ctx, entry) },
        )
    }
    val availableFolders = remember(snapshot) {
        snapshot.items.map { it.entry.folder.ifEmpty { it.entry.bucket } }.filter { it.isNotBlank() }.distinct().sorted()
    }
    val hasAnyCompanions = remember(snapshot, allEntries) {
        snapshot.items.filter { it.state == "succeeded" }.any { item ->
            dev.randoteam.shrink.data.cleanup.LivePhotoCompanions.hasCompanions(item.entry, allEntries)
        }
    }

    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { result ->
        val pending = pendingTrash
        pendingTrash = null
        if (pending == null) return@rememberLauncherForActivityResult
        if (result.resultCode == Activity.RESULT_OK) {
            val verified = DeleteRequestFlow.verifyMediaStore(ctx, pending.mediaTargets)
            val outcome = CleanupOutcome(
                deletedSourceIds = pending.directDeletedIds + verified.deletedSourceIds,
                deletedCompanionCount = pending.directCompanions + verified.deletedCompanionCount,
                failedLabels = pending.directFailures + verified.failedLabels,
                skippedReasons = pending.skippedReasons,
                rejected = false,
            )
            onCompleted(outcome)
        } else {
            val hadDirect = pending.directDeletedIds.isNotEmpty() || pending.directCompanions > 0
            val outcome = CleanupOutcome(
                deletedSourceIds = pending.directDeletedIds,
                deletedCompanionCount = pending.directCompanions,
                failedLabels = pending.directFailures + pending.mediaTargets.map { AppText.str(R.string.l10n_0466, it.label) },
                skippedReasons = pending.skippedReasons,
                rejected = !hadDirect && pending.directFailures.isEmpty(),
            )
            onCompleted(outcome)
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(AppText.str(R.string.l10n_0467)) },
        text = {
            CleanupDialogContent(
                plan = plan,
                selection = selection,
                availableFolders = availableFolders,
                hasAnyCompanions = hasAnyCompanions,
                notice = failureNotice,
                onSelectionChange = { newSelection ->
                    selection = newSelection.copy(confirmed = false)
                },
                onConfirmChecked = { checked -> selection = selection.copy(confirmed = checked) },
                onConfirm = {
                    val targets = SourceCleanup.targetsOf(plan)
                    val split = DeleteRequestFlow.split(targets)
                    val direct = DeleteRequestFlow.deleteDirect(ctx, split.direct)
                    val skippedReasons = plan.skipped.map { "${it.entry.name}: ${it.reason}" }
                    if (split.mediaStore.isEmpty()) {
                        val outcome = CleanupOutcome(
                            deletedSourceIds = direct.deletedSourceIds,
                            deletedCompanionCount = direct.deletedCompanionCount,
                            failedLabels = direct.failedLabels,
                            skippedReasons = skippedReasons,
                        )
                        onCompleted(outcome)
                    } else {
                        val sender: IntentSender? = MediaStoreTrash.createTrashIntentSender(ctx, split.mediaStore.map { android.net.Uri.parse(it.uri) })
                        if (sender == null) {
                            failureNotice = AppText.str(R.string.l10n_0468)
                            val outcome = CleanupOutcome(
                                deletedSourceIds = direct.deletedSourceIds,
                                deletedCompanionCount = direct.deletedCompanionCount,
                                failedLabels = direct.failedLabels + split.mediaStore.map { AppText.str(R.string.l10n_0469, it.label) },
                                skippedReasons = skippedReasons,
                            )
                            onCompleted(outcome)
                        } else {
                            pendingTrash = PendingTrash(
                                direct.deletedSourceIds, direct.deletedCompanionCount, direct.failedLabels,
                                split.mediaStore, skippedReasons,
                            )
                            launcher.launch(IntentSenderRequest.Builder(sender).build())
                        }
                    }
                },
                onDismiss = onDismiss,
            )
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(AppText.str(R.string.l10n_0166)) }
        },
    )
}

@Composable
fun CleanupDialogContent(
    plan: CleanupPlan,
    selection: CleanupSelection,
    availableFolders: List<String>,
    hasAnyCompanions: Boolean,
    notice: String?,
    onSelectionChange: (CleanupSelection) -> Unit,
    onConfirmChecked: (Boolean) -> Unit,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth().heightIn(max = 460.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            AppText.str(R.string.l10n_0470),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(plan.summary, style = MaterialTheme.typography.titleSmall)
        Text(AppText.str(R.string.l10n_0471), style = MaterialTheme.typography.titleSmall)
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            CleanupScope.entries.forEach { scope ->
                FilterChip(
                    selected = selection.scope == scope,
                    onClick = { onSelectionChange(selection.copy(scope = scope)) },
                    label = { Text(scope.title, style = MaterialTheme.typography.labelMedium) },
                )
            }
        }
        if (selection.scope == CleanupScope.FOLDERS) {
            Text(AppText.str(R.string.l10n_0472), style = MaterialTheme.typography.labelLarge)
            Column {
                availableFolders.chunked(2).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        row.forEach { folder ->
                            FilterChip(
                                selected = folder in selection.folders,
                                onClick = {
                                    val updated = if (folder in selection.folders) selection.folders - folder else selection.folders + folder
                                    onSelectionChange(selection.copy(folders = updated))
                                },
                                label = { Text(folder, style = MaterialTheme.typography.labelMedium) },
                            )
                        }
                    }
                }
            }
        }
        if (hasAnyCompanions) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Checkbox(
                    checked = selection.includeLiveCompanions,
                    onCheckedChange = { onSelectionChange(selection.copy(includeLiveCompanions = it)) },
                    modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0473) },
                )
                Text(AppText.str(R.string.l10n_0474), style = MaterialTheme.typography.bodySmall)
            }
        }
        if (plan.eligible.isEmpty()) {
            Text(AppText.str(R.string.l10n_0475), style = MaterialTheme.typography.bodyMedium)
        } else {
            plan.eligible.forEach { candidate ->
                Column {
                    Text("${candidate.entry.name} — ${formatBytes(candidate.entry.sizeBytes)}", style = MaterialTheme.typography.bodyMedium)
                    if (candidate.companions.isNotEmpty()) {
                        Text(AppText.str(R.string.l10n_0476, candidate.companions.joinToString(", ") { it.name }), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
        if (plan.skipped.isNotEmpty()) {
            Text(AppText.str(R.string.l10n_0477, plan.skipped.size), style = MaterialTheme.typography.labelLarge)
            plan.skipped.take(8).forEach { skip ->
                Text("• ${skip.entry.name}: ${skip.reason}", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            if (plan.skipped.size > 8) Text(AppText.str(R.string.l10n_0478, plan.skipped.size - 8), style = MaterialTheme.typography.labelMedium)
        }
        notice?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(
                checked = selection.confirmed,
                onCheckedChange = onConfirmChecked,
                enabled = plan.eligible.isNotEmpty(),
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0479) },
            )
            Text(AppText.str(R.string.l10n_0480, plan.eligibleCount), style = MaterialTheme.typography.bodySmall)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            Button(
                onClick = onConfirm,
                enabled = selection.confirmed && plan.eligible.isNotEmpty(),
                modifier = Modifier.weight(1f),
            ) { Text(AppText.str(R.string.l10n_0481, plan.eligibleCount)) }
            TextButton(onClick = onDismiss, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0482)) }
        }
        Spacer(Modifier.height(4.dp))
    }
}
