package dev.randoteam.shrink.ui.plan

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.data.output.OutputDestination
import dev.randoteam.shrink.data.output.OutputLayoutPlanner
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.ui.output.LayoutPanel
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Экран плана (шаги 34–36): настройки, прогноз, дополнения, раскладка и запуск. */
@Composable
fun PlanScreen(
    context: Context,
    resumeTick: Int,
    selected: List<MediaEntry>,
    settings: AppSettings,
    viewModel: PlanViewModel,
    onSettingsChange: (AppSettings) -> Unit,
    onExcludeFiles: (Set<Long>) -> Unit,
    onStart: (List<MediaEntry>) -> Unit,
    modifier: Modifier = Modifier,
) {
    resumeTick
    val photos = selected.filter { it.kind == MediaKind.PHOTO }
    val videos = selected.filter { it.kind == MediaKind.VIDEO }
    val photoCfg = viewModel.photoCfg
    val videoCfg = viewModel.videoCfg
    val policies = viewModel.featurePolicies
    val estimates = remember(photos, videos, photoCfg, videoCfg, policies) {
        CoreBridge.estimateSelection(photos, videos, photoCfg, videoCfg, policies)
    }
    val freeBytes = remember(resumeTick) { OutputDestination.freeBytes(context) }
    val layout = remember(
        selected, photoCfg, videoCfg, settings.outputMode, settings.safTreeUri,
        settings.layoutMode, settings.layoutPhotoSubfolder, settings.layoutVideoSubfolder, settings.layoutRules,
    ) {
        OutputLayoutPlanner.plan(context, selected, photoCfg, videoCfg, settings)
    }
    val photoPlan = remember(photos, photoCfg, policies, viewModel.features) {
        CoreBridge.photoFeaturePlan(photos, viewModel.features, photoCfg, policies)
    }
    val videoPlan = remember(videos, videoCfg, policies, viewModel.features) {
        CoreBridge.videoFeaturePlan(videos, viewModel.features, videoCfg, policies)
    }
    val summary = remember(photoPlan, videoPlan, policies, viewModel.probeErrors, viewModel.featuresLoading) {
        FeatureSummaryViewModel.summarize(photoPlan, videoPlan, policies, viewModel.probeErrors, viewModel.featuresLoading)
    }
    val thermal = remember(settings.thermal) { CoreBridge.thermalStatus(settings.thermal) }
    val cores = remember { Runtime.getRuntime().availableProcessors() }
    val threads = remember(settings.powerMode, cores) { CoreBridge.powerThreads(settings.powerMode, cores) }

    val roomOk = estimates.error == null && estimates.high <= freeBytes
    val layoutOk = layout.error == null && layout.entries.size == selected.size
    val thermalOk = thermal.valid
    val hasErrors = summary.errors.isNotEmpty() || estimates.error != null || !layoutOk
    val blocked = summary.hasBlocking
    val canStart = selected.isNotEmpty() && layoutOk && !blocked && !hasErrors && roomOk && thermalOk

    Column(modifier = modifier.fillMaxWidth().padding(ShrinkSpacing.md), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm)) {
        EstimateSummary(
            selectedCount = selected.size,
            photosCount = photos.size,
            videosCount = videos.size,
            inputBytes = selected.sumOf { it.sizeBytes },
            estimates = estimates,
            freeBytes = freeBytes,
            roomOk = roomOk,
            powerLabel = AppText.str(R.string.l10n_0429, settings.powerMode, settings.powerTitle, threads, cores, if (settings.smartPhoto) AppText.str(R.string.l10n_0587) else AppText.str(R.string.l10n_0588)),
        )
        if (photos.isNotEmpty()) {
            PhotoSettingsPanel(cfg = photoCfg, onChange = { viewModel.photoCfg = it })
        }
        if (videos.isNotEmpty()) {
            VideoSettingsPanel(cfg = videoCfg, onChange = { viewModel.videoCfg = it })
        }
        FeaturePanel(
            summary = summary,
            selected = selected,
            onPolicyChange = viewModel::setPolicy,
            onRemoveBlocked = viewModel::removePolicies,
            onExcludeBlockedFiles = onExcludeFiles,
            probeDone = viewModel.probeDone,
            probeTotal = viewModel.probeTotal,
            probeCancelled = viewModel.probeCancelled,
            onCancelProbe = viewModel::cancelProbe,
            onRetryProbe = viewModel::retryProbe,
        )
        LayoutPanel(
            settings = settings,
            layout = layout,
            selected = selected,
            onSettingsChange = onSettingsChange,
        )
        if (!thermalOk) {
            Text(
                AppText.str(R.string.l10n_0430, thermal.error ?: AppText.str(R.string.l10n_0589)),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        Spacer(Modifier.height(4.dp))
        Button(onClick = { onStart(selected) }, enabled = canStart, modifier = Modifier.fillMaxWidth()) {
            Text(
                when {
                    selected.isEmpty() -> AppText.str(R.string.l10n_0431)
                    blocked -> AppText.str(R.string.l10n_0432)
                    !layoutOk -> AppText.str(R.string.l10n_0433)
                    hasErrors -> AppText.str(R.string.l10n_0434)
                    !roomOk -> AppText.str(R.string.l10n_0435)
                    !thermalOk -> AppText.str(R.string.l10n_0436)
                    else -> AppText.str(R.string.l10n_0437, selected.size, formatBytes(selected.sumOf { it.sizeBytes }))
                },
            )
        }
    }
}
