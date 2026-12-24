package dev.randoteam.shrink.ui.compare

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

private enum class PhotoCompareMode(val title: String) {
    SHUTTER(AppText.str(R.string.l10n_0134)),
    PAN(AppText.str(R.string.l10n_0135)),
}

/**
 * Фото «до/после» (шаг 44): шторка/свайп, синхронный зум до 400%, панорамирование,
 * общий слой графических преобразований для обоих изображений.
 */
@Composable
fun PhotoCompare(
    beforeUri: String,
    afterUri: String,
    aspectRatio: Float = 4f / 3f,
    loadImages: Boolean = true,
    modifier: Modifier = Modifier,
) {
    var split by remember { mutableFloatStateOf(0.5f) }
    var zoom by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    var mode by remember { mutableStateOf(PhotoCompareMode.SHUTTER) }
    val ratio = if (aspectRatio.isFinite() && aspectRatio > 0f) aspectRatio else 4f / 3f
    val maxOffset = 200f * (zoom - 1f)

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
        Box(
            modifier = Modifier.fillMaxWidth().aspectRatio(ratio).clip(RoundedCornerShape(12.dp))
                .background(MaterialTheme.colorScheme.surfaceContainer)
                .semantics { contentDescription = AppText.str(R.string.l10n_0136, (split * 100).toInt(), (zoom * 100).toInt()) }
                .pointerInput(mode, zoom) {
                    detectDragGestures { change, dragAmount ->
                        change.consume()
                        if (mode == PhotoCompareMode.SHUTTER) {
                            val widthPx = size.width.coerceAtLeast(1)
                            split = (split + dragAmount.x / widthPx).coerceIn(0.02f, 0.98f)
                        } else if (zoom > 1f) {
                            offset = Offset(
                                (offset.x + dragAmount.x).coerceIn(-maxOffset, maxOffset),
                                (offset.y + dragAmount.y).coerceIn(-maxOffset, maxOffset),
                            )
                        }
                    }
                },
        ) {
            val transform = Modifier.fillMaxSize().graphicsLayer {
                scaleX = zoom
                scaleY = zoom
                translationX = offset.x
                translationY = offset.y
            }
            if (loadImages) {
                AsyncImage(
                    model = beforeUri,
                    contentDescription = AppText.str(R.string.l10n_0117),
                    contentScale = ContentScale.Crop,
                    modifier = transform,
                )
            } else {
                Box(transform.background(MaterialTheme.colorScheme.secondary.copy(alpha = 0.35f)), contentAlignment = Alignment.Center) {
                    Text(AppText.str(R.string.l10n_0117), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
                }
            }
            Box(
                modifier = Modifier.fillMaxSize().drawWithContent {
                    clipRect(left = 0f, top = 0f, right = size.width * split, bottom = size.height) {
                        this@drawWithContent.drawContent()
                    }
                },
            ) {
                if (loadImages) {
                    AsyncImage(
                        model = afterUri,
                        contentDescription = AppText.str(R.string.l10n_0137),
                        contentScale = ContentScale.Crop,
                        modifier = transform,
                    )
                } else {
                    Box(transform.background(MaterialTheme.colorScheme.primary.copy(alpha = 0.35f)), contentAlignment = Alignment.Center) {
                        Text(AppText.str(R.string.l10n_0137), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurface)
                    }
                }
            }
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawLine(
                    color = Color.White,
                    start = Offset(size.width * split, 0f),
                    end = Offset(size.width * split, size.height),
                    strokeWidth = 3.dp.toPx(),
                )
            }
            Text(
                AppText.str(R.string.l10n_0117), style = MaterialTheme.typography.labelMedium, color = Color.White,
                modifier = Modifier.align(Alignment.TopStart).padding(8.dp).background(Color.Black.copy(alpha = 0.5f), RoundedCornerShape(4.dp)).padding(horizontal = 6.dp, vertical = 2.dp),
            )
            Text(
                AppText.str(R.string.l10n_0138, (zoom * 100).toInt()), style = MaterialTheme.typography.labelMedium, color = Color.White,
                modifier = Modifier.align(Alignment.TopEnd).padding(8.dp).background(Color.Black.copy(alpha = 0.5f), RoundedCornerShape(4.dp)).padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), verticalAlignment = Alignment.CenterVertically) {
            PhotoCompareMode.entries.forEach { option ->
                FilterChip(selected = mode == option, onClick = { mode = option }, label = { Text(option.title) })
            }
            TextButton(onClick = {
                split = 0.5f
                zoom = 1f
                offset = Offset.Zero
                mode = PhotoCompareMode.SHUTTER
            }) { Text(AppText.str(R.string.l10n_0139)) }
        }
        Text(AppText.str(R.string.l10n_0140, (split * 100).toInt()), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = split,
            onValueChange = { split = it.coerceIn(0.02f, 0.98f) },
            valueRange = 0f..1f,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0141, (split * 100).toInt()) },
        )
        Text(AppText.str(R.string.l10n_0142, (zoom * 100).toInt()), style = MaterialTheme.typography.labelLarge)
        Slider(
            value = zoom,
            onValueChange = {
                zoom = it.coerceIn(1f, 4f)
                if (zoom == 1f) offset = Offset.Zero
                else {
                    val limit = 200f * (zoom - 1f)
                    offset = Offset(offset.x.coerceIn(-limit, limit), offset.y.coerceIn(-limit, limit))
                }
            },
            valueRange = 1f..4f,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0143, (zoom * 100).toInt()) },
        )
        Text(
            if (mode == PhotoCompareMode.SHUTTER) AppText.str(R.string.l10n_0144)
            else AppText.str(R.string.l10n_0145),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
