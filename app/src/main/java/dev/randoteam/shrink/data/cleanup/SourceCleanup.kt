package dev.randoteam.shrink.data.cleanup

import androidx.annotation.StringRes
import dev.randoteam.shrink.ConversionSnapshot
import dev.randoteam.shrink.R
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.AppText

enum class CleanupScope(@StringRes val titleRes: Int) {
    ALL(R.string.cleanup_scope_all),
    PHOTOS(R.string.cleanup_scope_photos),
    VIDEOS(R.string.cleanup_scope_videos),
    FOLDERS(R.string.cleanup_scope_folders),
    ;

    val title: String get() = dev.randoteam.shrink.AppText.str(titleRes)
}

data class CleanupSelection(
    val scope: CleanupScope = CleanupScope.ALL,
    val folders: Set<String> = emptySet(),
    val includeLiveCompanions: Boolean = false,
    val confirmed: Boolean = false,
)

data class CleanupCompanionRef(
    val mediaId: Long?,
    val name: String,
    val uri: String,
)

data class CleanupCandidate(
    val entry: MediaEntry,
    val outputUri: String,
    val outputBytes: Long,
    val companions: List<CleanupCompanionRef>,
)

data class CleanupSkip(
    val entry: MediaEntry,
    val reason: String,
)

data class CleanupPlan(
    val eligible: List<CleanupCandidate>,
    val skipped: List<CleanupSkip>,
    val scope: CleanupSelection,
) {
    val eligibleCount: Int get() = eligible.size
    val companionCount: Int get() = eligible.sumOf { it.companions.size }
    val eligibleInputBytes: Long get() = eligible.sumOf { it.entry.sizeBytes }
    val summary: String
        get() = AppText.str(R.string.l10n_0060, eligible.size) +
            (if (companionCount > 0) AppText.str(R.string.l10n_0061, companionCount) else "") +
            AppText.str(R.string.l10n_0062, skipped.size)
}

data class CleanupTarget(
    val label: String,
    val uri: String,
    val sourceEntryId: Long?,
    val isCompanion: Boolean,
    val kind: String,
)

data class CleanupOutcome(
    val deletedSourceIds: Set<Long> = emptySet(),
    val deletedCompanionCount: Int = 0,
    val failedLabels: List<String> = emptyList(),
    val skippedReasons: List<String> = emptyList(),
    val rejected: Boolean = false,
) {
    val deletedAny: Boolean get() = deletedSourceIds.isNotEmpty() || deletedCompanionCount > 0
    val summary: String
        get() {
            val parts = mutableListOf<String>()
            if (rejected) parts += AppText.str(R.string.l10n_0063)
            parts += AppText.str(R.string.l10n_0064, deletedSourceIds.size)
            if (deletedCompanionCount > 0) parts += AppText.str(R.string.l10n_0065, deletedCompanionCount)
            if (failedLabels.isNotEmpty()) {
                parts += AppText.str(R.string.l10n_0066, failedLabels.size, failedLabels.take(3).joinToString("; "))
            }
            if (skippedReasons.isNotEmpty()) parts += AppText.str(R.string.l10n_0067, skippedReasons.size)
            return parts.joinToString(" · ")
        }
}

/**
 * Правила безопасного удаления (шаг 43): по умолчанию исходники сохраняются; удалять
 * можно только подтверждённые успешные с post-probe результатом (outputUri+bytes+нет ошибки),
 * результат должен существовать, а Live Photo без согласия на компаньонов пропускается.
 */
object SourceCleanup {
    fun buildPlan(
        snapshot: ConversionSnapshot,
        allMedia: List<MediaEntry>,
        selection: CleanupSelection,
        outputExists: (String) -> Boolean = { true },
        sourceExists: (MediaEntry) -> Boolean = { true },
    ): CleanupPlan {
        val eligible = mutableListOf<CleanupCandidate>()
        val skipped = mutableListOf<CleanupSkip>()
        if (!snapshot.finished) {
            return CleanupPlan(
                eligible = emptyList(),
                skipped = snapshot.items.map { CleanupSkip(it.entry, AppText.str(R.string.l10n_0068)) },
                scope = selection,
            )
        }
        for (item in snapshot.items) {
            val entry = item.entry
            when {
                item.state != "succeeded" -> {
                    skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0069, item.state))
                    continue
                }
                item.error != null -> {
                    skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0070, item.error))
                    continue
                }
                item.outputUri == null || item.outputBytes <= 0 -> {
                    skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0071))
                    continue
                }
                !outputExists(item.outputUri) -> {
                    skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0072))
                    continue
                }
                !sourceExists(entry) -> {
                    skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0073))
                    continue
                }
            }
            val matchesScope = when (selection.scope) {
                CleanupScope.ALL -> true
                CleanupScope.PHOTOS -> entry.kind == MediaKind.PHOTO
                CleanupScope.VIDEOS -> entry.kind == MediaKind.VIDEO
                CleanupScope.FOLDERS -> entry.folder in selection.folders || entry.bucket in selection.folders
            }
            if (!matchesScope) {
                skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0074, selection.scope.title))
                continue
            }
            val companions = LivePhotoCompanions.find(entry, allMedia)
            val unresolved = LivePhotoCompanions.unresolvedUriNames(entry, companions)
            if ((companions.isNotEmpty() || entry.companionUris.isNotEmpty()) && !selection.includeLiveCompanions) {
                skipped += CleanupSkip(entry, AppText.str(R.string.l10n_0075))
                continue
            }
            val refs = companions.map { CleanupCompanionRef(it.id, it.name, it.uri.toString()) } +
                unresolved.map { CleanupCompanionRef(null, it, findExplicitUri(entry.companionUris, it)) }
            eligible += CleanupCandidate(entry, item.outputUri!!, item.outputBytes, refs)
        }
        return CleanupPlan(eligible, skipped, selection)
    }

    private fun findExplicitUri(uris: List<String>, name: String): String =
        uris.firstOrNull { uri -> uri == name || uri.substringAfterLast('/') == name } ?: name

    fun foldersOf(plan: CleanupPlan): List<String> =
        plan.eligible.map { it.entry.folder.ifEmpty { it.entry.bucket } }.filter { it.isNotBlank() }.distinct().sorted()

    fun targetsOf(plan: CleanupPlan): List<CleanupTarget> = buildList {
        for (candidate in plan.eligible) {
            add(CleanupTarget(candidate.entry.name, candidate.entry.uri.toString(), candidate.entry.id, false, candidate.entry.kind.name.lowercase()))
            candidate.companions.forEach { comp ->
                add(CleanupTarget(comp.name, comp.uri, comp.mediaId, true, "video"))
            }
        }
    }
}
