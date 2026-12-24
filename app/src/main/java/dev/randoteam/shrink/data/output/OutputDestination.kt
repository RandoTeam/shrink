package dev.randoteam.shrink.data.output

import android.content.Context
import android.net.Uri
import dev.randoteam.shrink.AppSettings
import java.io.File
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Назначение результатов (шаг 33): MediaStore по умолчанию или persistable SAF-дерево. */
object OutputDestination {
    const val MEDIASTORE = "mediastore"
    const val SAF = "saf"

    enum class Mode { MEDIASTORE, SAF }

    fun mode(settings: AppSettings): Mode = if (settings.outputMode == SAF) Mode.SAF else Mode.MEDIASTORE

    fun safTreeUri(settings: AppSettings): Uri? = settings.safTreeUri?.takeIf { it.isNotBlank() }?.let(Uri::parse)

    fun label(settings: AppSettings): String = when (mode(settings)) {
        Mode.MEDIASTORE -> AppText.str(R.string.l10n_0081)
        Mode.SAF -> safTreeUri(settings)?.let { AppText.str(R.string.l10n_0082, it) } ?: AppText.str(R.string.l10n_0083)
    }

    /** Возвращает текст ошибки или null, если назначение готово к записи. */
    fun validate(context: Context, settings: AppSettings): String? = when (mode(settings)) {
        Mode.MEDIASTORE -> null
        Mode.SAF -> {
            val tree = safTreeUri(settings)
            when {
                tree == null -> AppText.str(R.string.l10n_0084)
                !SafSink.hasPersistablePermission(context, tree) ->
                    AppText.str(R.string.l10n_0085)
                else -> SafSink.probeTree(context, tree)
            }
        }
    }

    /** Свободное место на внешнем томе, куда обычно пишутся результаты. */
    fun freeBytes(context: Context): Long {
        val candidates = listOfNotNull(
            try { context.getExternalFilesDir(null) } catch (_: Throwable) { null },
            try { File("/storage/emulated/0") } catch (_: Throwable) { null },
        )
        for (dir in candidates) {
            try {
                val stat = android.os.StatFs(dir.path)
                if (stat.availableBytes > 0) return stat.availableBytes
            } catch (_: Throwable) {
            }
        }
        return try {
            context.filesDir.let { android.os.StatFs(it.path).availableBytes }
        } catch (_: Throwable) {
            0L
        }
    }
}
