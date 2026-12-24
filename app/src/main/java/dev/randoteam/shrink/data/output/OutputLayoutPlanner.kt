package dev.randoteam.shrink.data.output

import android.content.Context
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.VideoConfig
import dev.randoteam.shrink.formatBytes
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Связка выбора назначения (шаг 33) и раскладки (шаг 34) с Rust `plan_layout`. */
object OutputLayoutPlanner {
    fun plan(
        context: Context,
        entries: List<MediaEntry>,
        photoCfg: PhotoConfig,
        videoCfg: VideoConfig,
        settings: AppSettings,
    ): CoreBridge.LayoutPlanView {
        OutputDestination.validate(context, settings)?.let { error ->
            return CoreBridge.LayoutPlanView(entries = emptyList(), error = error)
        }
        val existing = when (OutputDestination.mode(settings)) {
            OutputDestination.Mode.MEDIASTORE -> MediaStoreSink.existingPaths(context)
            OutputDestination.Mode.SAF -> {
                val tree = OutputDestination.safTreeUri(settings)!!
                try {
                    SafSink.listExistingPaths(context, tree)
                } catch (e: Exception) {
                    return CoreBridge.LayoutPlanView(emptyList(), AppText.str(R.string.l10n_0086, e.message), emptyList())
                }
            }
        }
        return CoreBridge.layoutPlan(
            entries = entries,
            photoCfg = photoCfg,
            videoCfg = videoCfg,
            layoutMode = settings.layoutMode,
            photoSubfolder = settings.layoutPhotoSubfolder,
            videoSubfolder = settings.layoutVideoSubfolder,
            rules = settings.layoutRules,
            existingPaths = existing,
        )
    }

    /** Проверка свободного места и записи до старта; null — ок. */
    fun preflight(context: Context, settings: AppSettings, highBytes: Long): String? {
        OutputDestination.validate(context, settings)?.let { return it }
        val free = OutputDestination.freeBytes(context)
        if (highBytes > free) {
            return AppText.str(R.string.l10n_0087, formatBytes(highBytes), formatBytes(free))
        }
        return null
    }
}
