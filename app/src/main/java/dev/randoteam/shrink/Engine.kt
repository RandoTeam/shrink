package dev.randoteam.shrink

import android.content.Context
import android.os.Environment
import java.io.File

/**
 * Android-обвязка, оставшаяся в Kotlin (шаги 25.1/39.1/33):
 * путь к нативному FFmpeg для Rust-раннера, датчик батареи и копирование входа
 * из ContentResolver во временный файл. Публикация — в `data/output`.
 */
object Engine {
    fun ffmpeg(context: Context): File = File(context.applicationInfo.nativeLibraryDir, "libffmpeg.so")

    fun inputFor(context: Context, entry: MediaEntry, dir: File): File {
        // Content URI не читается дочерним FFmpeg напрямую — копируем вход в staging.
        val ext = entry.extension.ifEmpty { if (entry.kind == MediaKind.PHOTO) "img" else "mp4" }
        val file = File(dir, "input_${entry.id}.$ext")
        if (file.exists() && file.length() == entry.sizeBytes) return file
        context.contentResolver.openInputStream(entry.uri)?.use { input ->
            file.outputStream().use { output -> input.copyTo(output) }
        } ?: throw IllegalStateException(AppText.str(R.string.l10n_0050, entry.name))
        return file
    }

    fun hasAllFilesAccess(): Boolean = Environment.isExternalStorageManager()
}
