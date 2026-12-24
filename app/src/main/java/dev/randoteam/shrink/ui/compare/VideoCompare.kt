package dev.randoteam.shrink.ui.compare

import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import kotlinx.coroutines.delay
import kotlin.math.abs
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/**
 * Видео «до/после» на Media3 (шаг 44): два ExoPlayer синхронно (play/pause/seek),
 * слайдер позиции, покадровый fallback ±100 мс и честное сообщение об ошибке декодера.
 */
@Composable
fun VideoCompare(
    beforeUri: String,
    afterUri: String,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val beforePlayer = remember { ExoPlayer.Builder(context).build() }
    val afterPlayer = remember { ExoPlayer.Builder(context).build() }
    var ready by remember { mutableStateOf(false) }
    var playing by remember { mutableStateOf(false) }
    var positionMs by remember { mutableLongStateOf(0L) }
    var durationMs by remember { mutableLongStateOf(0L) }
    var playbackError by remember { mutableStateOf<String?>(null) }

    DisposableEffect(beforeUri, afterUri) {
        val listener = object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_READY) {
                    if (beforePlayer.playbackState == Player.STATE_READY && afterPlayer.playbackState == Player.STATE_READY) {
                        ready = true
                        val d = beforePlayer.duration
                        if (d > 0) durationMs = d
                    }
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                playbackError = AppText.str(R.string.l10n_0146, error.errorCodeName, error.message ?: error.cause?.message ?: AppText.str(R.string.l10n_0584))
                playing = false
                beforePlayer.playWhenReady = false
                afterPlayer.playWhenReady = false
            }
        }
        beforePlayer.addListener(listener)
        afterPlayer.addListener(listener)
        try {
            beforePlayer.setMediaItem(MediaItem.fromUri(Uri.parse(beforeUri)))
            afterPlayer.setMediaItem(MediaItem.fromUri(Uri.parse(afterUri)))
            beforePlayer.prepare()
            afterPlayer.prepare()
        } catch (e: Exception) {
            playbackError = e.message ?: e.javaClass.simpleName
        }
        onDispose {
            beforePlayer.removeListener(listener)
            afterPlayer.removeListener(listener)
            beforePlayer.release()
            afterPlayer.release()
        }
    }

    LaunchedEffect(Unit) {
        while (true) {
            delay(100)
            if (playing && ready && playbackError == null) {
                val pos = beforePlayer.currentPosition.coerceAtLeast(0L)
                durationMs = beforePlayer.duration.takeIf { it > 0 } ?: durationMs
                if (afterPlayer.playbackState == Player.STATE_READY && abs(afterPlayer.currentPosition - pos) > 150) {
                    afterPlayer.seekTo(pos)
                }
                positionMs = pos
                if (beforePlayer.playbackState == Player.STATE_ENDED) {
                    playing = false
                    afterPlayer.playWhenReady = false
                }
            }
        }
    }

    fun seekBoth(ms: Long) {
        val target = if (durationMs > 0) ms.coerceIn(0L, durationMs) else ms.coerceAtLeast(0L)
        positionMs = target
        beforePlayer.seekTo(target)
        afterPlayer.seekTo(target)
    }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
        Box(
            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp)).background(Color.Black),
        ) {
            AndroidView(
                factory = { ctx -> PlayerView(ctx).apply { player = beforePlayer; useController = false } },
                modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f),
            )
            Text(
                AppText.str(R.string.l10n_0117), style = MaterialTheme.typography.labelMedium, color = Color.White,
                modifier = Modifier.align(Alignment.TopStart).padding(6.dp).background(Color.Black.copy(alpha = 0.55f), RoundedCornerShape(4.dp)).padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
        Box(
            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(12.dp)).background(Color.Black),
        ) {
            AndroidView(
                factory = { ctx -> PlayerView(ctx).apply { player = afterPlayer; useController = false } },
                modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f),
            )
            Text(
                AppText.str(R.string.l10n_0147), style = MaterialTheme.typography.labelMedium, color = Color.White,
                modifier = Modifier.align(Alignment.TopStart).padding(6.dp).background(Color.Black.copy(alpha = 0.55f), RoundedCornerShape(4.dp)).padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
        playbackError?.let { error ->
            Text(
                AppText.str(R.string.l10n_0148, error),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodySmall,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), verticalAlignment = Alignment.CenterVertically) {
            Button(
                onClick = {
                    val next = !playing
                    playing = next
                    if (next && beforePlayer.playbackState == Player.STATE_ENDED) seekBoth(0L)
                    beforePlayer.playWhenReady = next
                    afterPlayer.playWhenReady = next
                },
                enabled = ready && playbackError == null,
                modifier = Modifier.semantics { contentDescription = if (playing) AppText.str(R.string.l10n_0149) else AppText.str(R.string.l10n_0150) },
            ) { Text(if (playing) AppText.str(R.string.l10n_0151) else AppText.str(R.string.l10n_0152)) }
            OutlinedButton(
                onClick = { seekBoth((positionMs - 100L).coerceAtLeast(0L)) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0153) },
            ) { Text(AppText.str(R.string.l10n_0154)) }
            OutlinedButton(
                onClick = { seekBoth(positionMs + 100L) },
                modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0155) },
            ) { Text(AppText.str(R.string.l10n_0156)) }
            OutlinedButton(onClick = { seekBoth(0L) }) { Text(AppText.str(R.string.l10n_0157)) }
        }
        Text(
            AppText.str(R.string.l10n_0158, positionMs / 1000, String.format(java.util.Locale.ROOT, "%03d", (positionMs % 1000).toInt())) +
                if (durationMs > 0) AppText.str(R.string.l10n_0159, durationMs / 1000) else "",
            style = MaterialTheme.typography.labelLarge,
        )
        Slider(
            value = if (durationMs > 0) positionMs.toFloat().coerceIn(0f, durationMs.toFloat()) else 0f,
            onValueChange = { value -> seekBoth(value.toLong()) },
            valueRange = 0f..(if (durationMs > 0) durationMs.toFloat() else 1f),
            enabled = durationMs > 0,
            modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0160) },
        )
        Text(
            AppText.str(R.string.l10n_0161),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
