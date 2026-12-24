package dev.randoteam.shrink.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Тональная полоса занятости: фото/видео/свободно (шаг 31). */
@Composable
fun StorageBar(
    totalBytes: Long?,
    photosBytes: Long,
    videosBytes: Long,
    freeBytes: Long?,
    modifier: Modifier = Modifier,
) {
    val total = totalBytes?.takeIf { it > 0 }
    val usedMedia = (photosBytes + videosBytes).coerceAtLeast(0L)
    val desc = if (total == null) AppText.str(R.string.l10n_0238) else
        AppText.str(R.string.l10n_0239, photosBytes + videosBytes, freeBytes ?: 0, total)
    Row(
        modifier = modifier.fillMaxWidth().height(14.dp).clip(RoundedCornerShape(8.dp))
            .background(MaterialTheme.colorScheme.surfaceContainer)
            .semantics { contentDescription = desc },
    ) {
        if (total == null) return@Row
        val photoWeight = (photosBytes.toFloat() / total).coerceIn(0f, 1f)
        val videoWeight = (videosBytes.toFloat() / total).coerceIn(0f, 1f - photoWeight)
        val freeWeight = ((freeBytes ?: 0L).toFloat() / total).coerceIn(0f, 1f - photoWeight - videoWeight)
        if (photoWeight > 0f) {
            Box(Modifier.weight(photoWeight).fillMaxWidth().height(14.dp).background(MaterialTheme.colorScheme.primary))
        }
        if (videoWeight > 0f) {
            Box(Modifier.weight(videoWeight).fillMaxWidth().height(14.dp).background(MaterialTheme.colorScheme.secondary))
        }
        if (freeWeight > 0f) {
            Box(Modifier.weight(freeWeight).fillMaxWidth().height(14.dp).background(MaterialTheme.colorScheme.tertiary.copy(alpha = 0.6f)))
        }
        val remaining = (1f - photoWeight - videoWeight - freeWeight).coerceAtLeast(0f)
        if (remaining > 0.0001f) {
            Box(Modifier.weight(remaining).fillMaxWidth().height(14.dp).background(MaterialTheme.colorScheme.outlineVariant))
        }
    }
}
