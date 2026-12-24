package dev.randoteam.shrink.ui.home

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.data.storage.StorageStatsRepository
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.StorageMetricRow
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun HomeScreen(
    context: Context,
    resumeTick: Int,
    entries: List<MediaEntry>,
    onOpenLibrary: () -> Unit,
    onOpenSettings: () -> Unit,
    onRefresh: () -> Unit,
    onOpenAccessSetup: () -> Unit,
    onOpenHistory: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    var stats by remember { mutableStateOf<StorageStatsRepository.StorageStats?>(null) }
    var loadError by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(true) }
    val access = remember(resumeTick) { AccessManager.status(context) }
    LaunchedEffect(entries, resumeTick) {
        loading = true
        loadError = null
        try {
            stats = withContext(Dispatchers.IO) { StorageStatsRepository.load(context, entries) }
            loading = false
        } catch (e: Exception) {
            loadError = e.message ?: e.javaClass.simpleName
            loading = false
        }
    }
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm)) {
        Text(AppText.str(R.string.l10n_0198), style = MaterialTheme.typography.titleLarge)
        when {
            loading && stats == null -> Text(AppText.str(R.string.l10n_0199))
            loadError != null -> Text(AppText.str(R.string.l10n_0200, loadError), color = MaterialTheme.colorScheme.error)
            stats != null -> HomeContent(
                stats = stats!!,
                access = access,
                onOpenLibrary = onOpenLibrary,
                onOpenSettings = onOpenSettings,
                onRefresh = onRefresh,
                onOpenAccessSetup = onOpenAccessSetup,
                onOpenHistory = onOpenHistory,
            )
        }
    }
}

@Composable
fun HomeContent(
    stats: StorageStatsRepository.StorageStats,
    access: AccessManager.Status,
    onOpenLibrary: () -> Unit,
    onOpenSettings: () -> Unit,
    onRefresh: () -> Unit,
    onOpenAccessSetup: () -> Unit,
    onOpenHistory: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm)) {
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0201), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            StorageBar(
                totalBytes = stats.externalTotal ?: stats.dataTotal,
                photosBytes = stats.breakdown.photosBytes,
                videosBytes = stats.breakdown.videosBytes,
                freeBytes = stats.availableFree,
            )
            Spacer(Modifier.height(ShrinkSpacing.xs))
            StorageMetricRow(
                AppText.str(R.string.l10n_0202),
                if (stats.externalFree != null && stats.externalTotal != null)
                    AppText.str(R.string.l10n_0203, formatBytes(stats.externalFree!!), formatBytes(stats.externalTotal!!))
                else AppText.str(R.string.l10n_0204),
            )
            StorageMetricRow(
                AppText.str(R.string.l10n_0205),
                if (stats.dataFree != null && stats.dataTotal != null)
                    AppText.str(R.string.l10n_0206, formatBytes(stats.dataFree!!), formatBytes(stats.dataTotal!!))
                else AppText.str(R.string.l10n_0204),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                Button(onClick = onRefresh) { Text(AppText.str(R.string.l10n_0168)) }
                if (onOpenHistory != null) OutlinedButton(onClick = onOpenHistory) { Text(AppText.str(R.string.l10n_0207)) }
            }
        }
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0208), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            LibraryBreakdown(stats.breakdown)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            when {
                stats.estimateError != null -> Text(
                    AppText.str(R.string.l10n_0209, stats.estimateError),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
                stats.breakdown.count == 0 -> Text(AppText.str(R.string.l10n_0210), style = MaterialTheme.typography.bodyMedium)
                else -> {
                    StorageMetricRow(AppText.str(R.string.l10n_0211), "≈ ${formatBytes(stats.estimateExpected ?: 0)}")
                    StorageMetricRow(
                        AppText.str(R.string.l10n_0212),
                        "${formatBytes(stats.estimateLow ?: 0)} – ${formatBytes(stats.estimateHigh ?: 0)}",
                    )
                    Text(AppText.str(R.string.l10n_0213), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0214), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            StorageMetricRow(AppText.str(R.string.l10n_0215), if (access.allFiles) AppText.str(R.string.l10n_0216) else AppText.str(R.string.l10n_0217))
            StorageMetricRow(AppText.str(R.string.l10n_0218), if (access.readImages || access.readVideo) AppText.str(R.string.l10n_0216) else if (access.userSelectedVisual) AppText.str(R.string.l10n_0219) else AppText.str(R.string.l10n_0220))
            StorageMetricRow(AppText.str(R.string.l10n_0221), if (access.notificationsGranted) AppText.str(R.string.l10n_0222) else AppText.str(R.string.l10n_0223))
            StorageMetricRow(AppText.str(R.string.l10n_0224), if (access.batteryOptimizationIgnored) AppText.str(R.string.l10n_0225) else AppText.str(R.string.l10n_0226))
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                Button(onClick = { onRefresh(); onOpenLibrary() }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0227)) }
                OutlinedButton(onClick = onOpenAccessSetup, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0228)) }
            }
            OutlinedButton(onClick = onOpenSettings, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0229)) }
        }
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0230), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Text(
                AppText.str(R.string.l10n_0231),
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
