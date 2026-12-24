package dev.randoteam.shrink.ui.compare

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun CompareScreen(
    request: CompareRequest?,
    context: Context = LocalContext.current,
    modifier: Modifier = Modifier,
) {
    if (request == null) {
        Column(modifier = modifier.fillMaxWidth().padding(ShrinkSpacing.md)) {
            Text(AppText.str(R.string.l10n_0103), style = MaterialTheme.typography.titleMedium)
            Text(AppText.str(R.string.l10n_0104), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        return
    }
    val entry = request.entry
    val kind = if (entry.kind == MediaKind.PHOTO) "photo" else "video"
    val outputUri = Uri.parse(request.outputUri)
    var metrics by remember(request) { mutableStateOf<CoreBridge.MetricsResult?>(null) }
    var metricsLoading by remember(request) { mutableStateOf(false) }
    var metricsError by remember(request) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    var originalProbe by remember(request) { mutableStateOf<CoreBridge.ProbeResult?>(null) }
    var outputProbe by remember(request) { mutableStateOf<CoreBridge.ProbeResult?>(null) }
    LaunchedEffect(request) {
        withContext(Dispatchers.IO) {
            val outputEntry = entry.copy(
                id = -1L,
                uri = outputUri,
                name = "result.${request.outputFormat.ifEmpty { "bin" }}",
                sizeBytes = request.outputBytes,
                mime = request.outputMime.ifEmpty { entry.mime },
                format = request.outputFormat.ifEmpty { entry.format },
                companionUris = emptyList(),
            )
            val orig = runCatching { CoreBridge.probeFeaturesForEntry(context, entry) }.getOrElse {
                CoreBridge.ProbeResult(entry.id, emptyList(), null, it.message ?: "probe error")
            }
            val out = runCatching { CoreBridge.probeFeaturesForEntry(context, outputEntry) }.getOrElse {
                CoreBridge.ProbeResult(-1L, emptyList(), null, it.message ?: "probe error")
            }
            withContext(Dispatchers.Main) {
                originalProbe = orig
                outputProbe = out
            }
        }
    }

    Column(
        modifier = modifier.fillMaxWidth().padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        Text(AppText.str(R.string.l10n_0105, entry.name), style = MaterialTheme.typography.titleLarge)
        Text(
            AppText.str(R.string.l10n_0106, entry.format.ifEmpty { entry.mime }, formatBytes(entry.sizeBytes), request.outputFormat, formatBytes(request.outputBytes)),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (entry.kind == MediaKind.PHOTO) {
            val ratio = if (entry.width > 0 && entry.height > 0) entry.width.toFloat() / entry.height.toFloat() else 4f / 3f
            PhotoCompare(beforeUri = entry.uri.toString(), afterUri = request.outputUri, aspectRatio = ratio)
        } else {
            VideoCompare(beforeUri = entry.uri.toString(), afterUri = request.outputUri)
        }
        MetricsPanel(
            entry = entry,
            outputUri = request.outputUri,
            outputBytes = request.outputBytes,
            outputFormat = request.outputFormat,
            result = metrics,
            loading = metricsLoading,
            error = metricsError,
            onRequestMetrics = {
                if (!metricsLoading) {
                    metricsLoading = true
                    metricsError = null
                    scope.launch {
                        val result = withContext(Dispatchers.IO) {
                            runCatching {
                                CoreBridge.compareMetricsForUris(
                                    context = context,
                                    inputUri = entry.uri,
                                    outputUri = outputUri,
                                    kind = kind,
                                    width = entry.width.takeIf { it > 0 },
                                    height = entry.height.takeIf { it > 0 },
                                )
                            }.getOrElse { CoreBridge.MetricsResult(error = it.message ?: it.javaClass.simpleName) }
                        }
                        metrics = result
                        metricsLoading = false
                    }
                }
            },
        )
        ShrinkCard(modifier = Modifier.fillMaxWidth()) {
            Text(AppText.str(R.string.l10n_0107), style = MaterialTheme.typography.titleMedium)
            Text(
                AppText.str(R.string.l10n_0108) + formatProbe(originalProbe),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                AppText.str(R.string.l10n_0109) + formatProbe(outputProbe),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                AppText.str(R.string.l10n_0110),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

private fun formatProbe(result: CoreBridge.ProbeResult?): String = when {
    result == null -> AppText.str(R.string.l10n_0111)
    result.error != null -> AppText.str(R.string.l10n_0112, result.error)
    result.features.isEmpty() -> AppText.str(R.string.l10n_0113, result.format ?: AppText.str(R.string.l10n_0583))
    else -> AppText.str(R.string.l10n_0114, result.format ?: "?", result.features.joinToString(", "))
}
