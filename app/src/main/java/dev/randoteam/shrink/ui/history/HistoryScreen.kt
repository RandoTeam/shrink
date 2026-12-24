package dev.randoteam.shrink.ui.history

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.ConversionState
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.data.jobs.HistoryFilter
import dev.randoteam.shrink.data.jobs.HistoryItem
import dev.randoteam.shrink.data.jobs.HistoryRecord
import dev.randoteam.shrink.data.jobs.JobHistoryRepository
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun HistoryScreen(
    repository: JobHistoryRepository,
    resumeTick: Int,
    onRetry: (List<MediaEntry>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var filter by remember { mutableStateOf(HistoryFilter.ALL) }
    var query by remember { mutableStateOf("") }
    var refresh by remember { mutableIntStateOf(0) }
    var records by remember { mutableStateOf<List<HistoryRecord>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }
    var notice by remember { mutableStateOf<String?>(null) }
    var pendingDelete by remember { mutableStateOf<String?>(null) }
    resumeTick

    LaunchedEffect(filter, query, refresh, resumeTick) {
        loading = true
        try {
            records = withContext(Dispatchers.IO) {
                repository.recoverInterruptedIfStale(ConversionState.state.value.running)
                repository.list(filter, query)
            }
            error = null
        } catch (e: Exception) {
            error = e.message ?: e.javaClass.simpleName
        }
        loading = false
    }

    Column(modifier = modifier.fillMaxWidth()) {
        HistoryContent(
            records = records,
            filter = filter,
            query = query,
            loading = loading,
            error = error,
            notice = notice,
            onFilter = { filter = it },
            onQuery = { query = it },
            onRefresh = { refresh++ },
            onRetry = { record ->
                val entries = record.retryableEntries
                if (entries.isEmpty()) {
                    notice = AppText.str(R.string.l10n_0162)
                } else {
                    onRetry(entries)
                }
            },
            onDelete = { pendingDelete = it.jobId },
            onOpen = { item -> notice = openOutput(context, item) },
            onShare = { item -> notice = shareOutput(context, item) },
        )
    }
    pendingDelete?.let { jobId ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text(AppText.str(R.string.l10n_0163)) },
            text = { Text(AppText.str(R.string.l10n_0164)) },
            confirmButton = {
                TextButton(onClick = {
                    repository.delete(jobId)
                    pendingDelete = null
                    refresh++
                }) { Text(AppText.str(R.string.l10n_0165)) }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text(AppText.str(R.string.l10n_0166)) } },
        )
    }
}

@Composable
fun HistoryContent(
    records: List<HistoryRecord>,
    filter: HistoryFilter,
    query: String,
    loading: Boolean,
    error: String?,
    notice: String?,
    onFilter: (HistoryFilter) -> Unit,
    onQuery: (String) -> Unit,
    onRefresh: () -> Unit,
    onRetry: (HistoryRecord) -> Unit,
    onDelete: (HistoryRecord) -> Unit,
    onOpen: (HistoryItem) -> Unit,
    onShare: (HistoryItem) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        Text(AppText.str(R.string.l10n_0167, records.size), style = MaterialTheme.typography.titleLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
            OutlinedButton(onClick = onRefresh) { Text(AppText.str(R.string.l10n_0168)) }
            Text(AppText.str(R.string.l10n_0169), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        OutlinedTextField(
            value = query,
            onValueChange = onQuery,
            label = { Text(AppText.str(R.string.l10n_0170)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            HistoryFilter.entries.take(3).forEach { option ->
                FilterChip(selected = filter == option, onClick = { onFilter(option) }, label = { Text(option.title) })
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            HistoryFilter.entries.drop(3).forEach { option ->
                FilterChip(selected = filter == option, onClick = { onFilter(option) }, label = { Text(option.title) })
            }
        }
        notice?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
        error?.let { Text(AppText.str(R.string.l10n_0171, it), color = MaterialTheme.colorScheme.error) }
        when {
            loading -> Text(AppText.str(R.string.l10n_0172), style = MaterialTheme.typography.bodyMedium)
            error == null && records.isEmpty() ->
                Text(
                    if (filter != HistoryFilter.ALL || query.isNotBlank()) AppText.str(R.string.l10n_0173)
                    else AppText.str(R.string.l10n_0174),
                    style = MaterialTheme.typography.bodyLarge,
                )
            else -> records.forEach { record -> HistoryCard(record, onRetry, onDelete, onOpen, onShare) }
        }
    }
}

@Composable
private fun HistoryCard(
    record: HistoryRecord,
    onRetry: (HistoryRecord) -> Unit,
    onDelete: (HistoryRecord) -> Unit,
    onOpen: (HistoryItem) -> Unit,
    onShare: (HistoryItem) -> Unit,
) {
    ShrinkCard {
        val date = remember(record.createdAtMs) {
            SimpleDateFormat("dd.MM.yyyy HH:mm", Locale.getDefault()).format(Date(record.createdAtMs))
        }
        Text("${statusTitle(record.status)} · $date", style = MaterialTheme.typography.titleMedium)
        Text(record.jobId, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(AppText.str(R.string.l10n_0175, record.totalItems, record.photos, record.videos, record.succeeded, record.failed, record.cancelled))
        Text(AppText.str(R.string.l10n_0176, formatBytes(record.beforeBytes), formatBytes(record.savedBytes.coerceAtLeast(0))))
        if (record.predictedLowBytes != null && record.predictedHighBytes != null) {
            Text(AppText.str(R.string.l10n_0177, formatBytes(record.predictedLowBytes ?: 0), formatBytes(record.predictedHighBytes ?: 0), formatBytes(record.predictedExpectedBytes ?: 0)))
        } else {
            Text(AppText.str(R.string.l10n_0178), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        record.pauseReason?.let { Text(AppText.str(R.string.l10n_0179, pauseTitle(it)), style = MaterialTheme.typography.bodySmall) }
        record.message?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        record.items.forEach { item ->
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("${stateIcon(item.state)} ${item.name}", style = MaterialTheme.typography.bodyMedium, maxLines = 1)
                    Text(
                        "${item.kind} · ${item.state} · ${formatBytes(item.sizeBytes)}" +
                            if (item.outputBytes > 0) " → ${formatBytes(item.outputBytes)}" else "",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    item.error?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.error) }
                    item.outputUri?.let { uri ->
                        Text(AppText.str(R.string.l10n_0180, item.outputUri), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2)
                    }
                }
                if (item.outputUri != null) {
                    TextButton(onClick = { onOpen(item) }) { Text(AppText.str(R.string.l10n_0181)) }
                    TextButton(onClick = { onShare(item) }) { Text(AppText.str(R.string.l10n_0182)) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
            Button(onClick = { onRetry(record) }, enabled = record.retryableEntries.isNotEmpty()) {
                Text(AppText.str(R.string.l10n_0183, record.retryableEntries.size))
            }
            OutlinedButton(onClick = { onDelete(record) }) { Text(AppText.str(R.string.l10n_0165)) }
        }
        if (record.retryableEntries.isEmpty()) {
            Text(AppText.str(R.string.l10n_0184), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

private fun statusTitle(status: String): String = when (status) {
    "running" -> AppText.str(R.string.l10n_0076)
    "completed" -> AppText.str(R.string.l10n_0185)
    "partially_completed" -> AppText.str(R.string.l10n_0186)
    "cancelled" -> AppText.str(R.string.l10n_0187)
    "failed" -> AppText.str(R.string.l10n_0010)
    "interrupted" -> AppText.str(R.string.l10n_0188)
    else -> status
}

private fun pauseTitle(reason: String): String = reason.split(',').joinToString(" + ") { part ->
    when (part.trim()) {
        "user" -> AppText.str(R.string.l10n_0189)
        "thermal" -> AppText.str(R.string.l10n_0190)
        "process_killed" -> AppText.str(R.string.l10n_0191)
        "fgs_timeout" -> AppText.str(R.string.l10n_0192)
        "service_destroyed" -> AppText.str(R.string.l10n_0193)
        else -> part
    }
}

private fun stateIcon(state: String): String = when (state) {
    "succeeded" -> "✓"
    "failed" -> "✕"
    "cancelled" -> "⊘"
    "interrupted" -> "⏸"
    else -> "•"
}

private fun openOutput(context: Context, item: HistoryItem): String? {
    val uri = item.outputUri?.let(Uri::parse) ?: return AppText.str(R.string.l10n_0194)
    val mime = if (item.kind == "video") "video/*" else "image/*"
    return try {
        context.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
        null
    } catch (e: Exception) {
        AppText.str(R.string.l10n_0195, e.message ?: AppText.str(R.string.l10n_0585))
    }
}

private fun shareOutput(context: Context, item: HistoryItem): String? {
    val uri = item.outputUri?.let(Uri::parse) ?: return AppText.str(R.string.l10n_0194)
    val mime = if (item.kind == "video") "video/*" else "image/*"
    return try {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.startActivity(Intent.createChooser(send, AppText.str(R.string.l10n_0196)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        null
    } catch (e: Exception) {
        AppText.str(R.string.l10n_0197, e.message ?: e.javaClass.simpleName)
    }
}
