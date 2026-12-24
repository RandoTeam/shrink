package dev.randoteam.shrink.ui.progress

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.randoteam.shrink.ConversionService
import dev.randoteam.shrink.ConversionSnapshot
import dev.randoteam.shrink.ConversionState
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

@Composable
fun ProgressScreen(
    ctx: Context,
    onOpenPlan: () -> Unit,
    onOpenLibrary: () -> Unit,
    onOpenResult: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ProgressContent(
        snapshot = ConversionState.state.value,
        onPause = { ctx.startService(Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_PAUSE)) },
        onResume = { ctx.startService(Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_RESUME)) },
        onCancel = { ctx.startService(Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_CANCEL)) },
        onOpenPlan = onOpenPlan,
        onOpenLibrary = onOpenLibrary,
        onOpenResult = onOpenResult,
        modifier = modifier,
    )
}

/** Презентационный слой прогресса (шаг 39/47): состояния паузы/температуры/результата. */
@Composable
fun ProgressContent(
    snapshot: ConversionSnapshot,
    onPause: () -> Unit,
    onResume: () -> Unit,
    onCancel: () -> Unit,
    onOpenPlan: () -> Unit,
    onOpenLibrary: () -> Unit,
    onOpenResult: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val snap = snapshot
    Column(modifier = modifier.fillMaxWidth()) {
        Text(if (snap.running) AppText.str(R.string.l10n_0453) else AppText.str(R.string.l10n_0118), style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(progress = { snap.overallPercent / 100f }, modifier = Modifier.fillMaxWidth())
        Text("${snap.overallPercent}% · ${snap.message}", fontWeight = FontWeight.Medium)
        if (snap.tempTenths != null) {
            Text(AppText.str(R.string.l10n_0454, snap.tempTenths, snap.stopC, snap.resumeC), fontSize = 13.sp)
        }
        snap.tempNote?.let { note ->
            Text(note, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Text(
            AppText.str(R.string.l10n_0455, snap.activeWorkers, snap.workers, if (snap.limitReason.isNotBlank()) " · ${snap.limitReason}" else ""),
            fontSize = 12.sp,
        )
        Spacer(Modifier.height(8.dp))
        if (snap.running) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = if (snap.userPaused) onResume else onPause) {
                    Text(if (snap.userPaused) AppText.str(R.string.l10n_0456) else AppText.str(R.string.l10n_0013))
                }
                OutlinedButton(onClick = onResume, enabled = !snap.thermalHold) { Text(AppText.str(R.string.l10n_0457)) }
                OutlinedButton(onClick = onCancel) { Text(AppText.str(R.string.l10n_0166)) }
            }
            if (snap.thermalHold) {
                Text(AppText.str(R.string.l10n_0458), color = MaterialTheme.colorScheme.error)
            }
            if (snap.userPaused) {
                Text(AppText.str(R.string.l10n_0459))
            }
        } else if (snap.finished) {
            Text(AppText.str(R.string.l10n_0460, snap.succeeded, snap.failed, snap.cancelled, formatBytes(snap.savedBytes.coerceAtLeast(0))), fontWeight = FontWeight.Medium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onOpenResult) { Text(AppText.str(R.string.l10n_0461)) }
                OutlinedButton(onClick = onOpenLibrary) { Text(AppText.str(R.string.l10n_0462)) }
                OutlinedButton(onClick = onOpenPlan) { Text(AppText.str(R.string.l10n_0463)) }
            }
            Text(AppText.str(R.string.l10n_0464), fontSize = 12.sp)
        } else {
            Text(AppText.str(R.string.l10n_0465))
            Button(onClick = onOpenPlan) { Text(AppText.str(R.string.l10n_0284)) }
        }
        Spacer(Modifier.height(10.dp))
        snap.items.forEach { item ->
            Column(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
                Text("${if (item.entry.kind == MediaKind.PHOTO) "🖼" else "🎬"} ${item.entry.name} — ${item.state} ${item.percent}%", fontSize = 13.sp)
                if (item.error != null) Text(item.error, fontSize = 11.sp, color = MaterialTheme.colorScheme.error)
            }
        }
    }
}
