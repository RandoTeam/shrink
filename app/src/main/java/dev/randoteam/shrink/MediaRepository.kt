package dev.randoteam.shrink

import android.content.Context
import dev.randoteam.shrink.data.media.MediaIndex
import dev.randoteam.shrink.data.media.MediaStoreRepository

object MediaRepository {
    fun load(context: Context): List<MediaEntry> {
        val result = MediaStoreRepository.loadAll(context)
        // Синхронизируем Rust-индекс батчами; ошибка ядра не скрывает список медиа.
        if (result.isNotEmpty()) runCatching { MediaIndex.rebuild(result) }
        return result
    }
}
