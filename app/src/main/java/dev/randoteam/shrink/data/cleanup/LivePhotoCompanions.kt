package dev.randoteam.shrink.data.cleanup

import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind

/**
 * Учёт компаньонов Live Photo (шаг 43): явный `companionUris` из модели + эвристика
 * парного MOV/MP4 с тем же базовым именем в той же папке. Компаньоны не удаляются
 * без явного согласия пользователя.
 */
object LivePhotoCompanions {
    private val videoExt = setOf("mov", "mp4", "m4v")

    private fun baseName(name: String): String = name.substringBeforeLast('.', name).lowercase()

    fun find(entry: MediaEntry, allMedia: List<MediaEntry>): List<MediaEntry> {
        if (entry.kind != MediaKind.PHOTO) return emptyList()
        val byId = LinkedHashMap<Long, MediaEntry>()
        val explicit = entry.companionUris.toSet()
        if (explicit.isNotEmpty()) {
            allMedia.filter { it.uri.toString() in explicit || it.name in explicit }.forEach { byId[it.id] = it }
        }
        val base = baseName(entry.name)
        val folder = entry.folder.trim('/').lowercase()
        allMedia.filter { candidate ->
            candidate.kind == MediaKind.VIDEO &&
                candidate.id != entry.id &&
                candidate.extension in videoExt &&
                baseName(candidate.name) == base &&
                candidate.folder.trim('/').lowercase() == folder
        }.forEach { byId.putIfAbsent(it.id, it) }
        return byId.values.toList()
    }

    /** Явные companionUris, которых нет в списке медиатеки (имя + uri). */
    fun unresolvedUriNames(entry: MediaEntry, resolved: List<MediaEntry>): List<String> {
        val resolvedUris = resolved.map { it.uri.toString() }.toSet()
        return entry.companionUris.filterNot { it in resolvedUris }.map { uri ->
            uri.substringAfterLast('/').ifEmpty { uri }
        }
    }

    fun hasCompanions(entry: MediaEntry, allMedia: List<MediaEntry>): Boolean =
        entry.companionUris.isNotEmpty() || find(entry, allMedia).isNotEmpty()
}
