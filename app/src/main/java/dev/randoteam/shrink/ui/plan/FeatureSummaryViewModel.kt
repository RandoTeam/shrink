package dev.randoteam.shrink.ui.plan

import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R
import dev.randoteam.shrink.data.media.FeatureSummaryMapper

/** Чистые агрегаты панели дополнений (шаг 36): счётчики, баннер, блокировка, файлы для исключения. */
object FeatureSummaryViewModel {
    data class Row(
        val kind: String,
        val entry: CoreBridge.FeaturePlanEntry,
        val policy: FeaturePolicy,
        val blocked: Boolean,
        val statusText: String,
    ) {
        val title: String get() = FeatureSummaryMapper.localizedTitle(entry)
        val switchEnabled: Boolean get() = entry.available
        val switchChecked: Boolean get() = entry.available && policy == FeaturePolicy.PRESERVE
    }

    data class Summary(
        val rows: List<Row>,
        val blockedRows: List<Row>,
        val blockedFileIds: Set<Long>,
        val blockedFileCount: Int,
        val errors: List<String>,
        val reasons: List<String>,
        val allowed: Boolean,
        val loading: Boolean,
    ) {
        val hasBlocking: Boolean get() = !allowed || blockedRows.isNotEmpty()
        val incompatibleFilesBanner: String?
            get() {
                if (blockedRows.isEmpty()) return null
                val names = blockedRows.joinToString(", ") { it.title }
                return AppText.str(R.string.l10n_0407, blockedFileCount, names)
            }
    }

    private fun policyOf(entry: CoreBridge.FeaturePlanEntry, policies: Map<String, FeaturePolicy>): FeaturePolicy =
        policies[entry.feature] ?: if (entry.policy == "remove") FeaturePolicy.REMOVE else FeaturePolicy.PRESERVE

    private fun rowFor(kind: String, entry: CoreBridge.FeaturePlanEntry, policies: Map<String, FeaturePolicy>): Row {
        val policy = policyOf(entry, policies)
        val incompatiblePreserve = entry.compatible == "incompatible" && policy == FeaturePolicy.PRESERVE
        val blocked = entry.available && (entry.outcome == "blocked" || incompatiblePreserve)
        val status = when {
            !entry.available -> AppText.str(R.string.l10n_0408)
            blocked -> AppText.str(R.string.l10n_0409)
            entry.outcome == "removed" || policy == FeaturePolicy.REMOVE && entry.available -> AppText.str(R.string.l10n_0410)
            else -> AppText.str(R.string.l10n_0411)
        }
        return Row(kind, entry, policy, blocked, status)
    }

    fun summarize(
        photoPlan: CoreBridge.FeaturePlanView,
        videoPlan: CoreBridge.FeaturePlanView,
        policies: Map<String, FeaturePolicy>,
        probeErrors: Map<Long, String>,
        loading: Boolean,
    ): Summary {
        val rows = buildList {
            photoPlan.entries.forEach { add(rowFor("photo", it, policies)) }
            videoPlan.entries.forEach { add(rowFor("video", it, policies)) }
        }
        val blockedRows = rows.filter { it.blocked }
        val blockedIds = blockedRows
            .flatMap { row -> row.entry.affectedFileIds.mapNotNull { it.toLongOrNull() } }
            .toSet()
        val errors = buildList {
            probeErrors.forEach { (id, err) -> add(AppText.str(R.string.l10n_0412, id, err)) }
            photoPlan.error?.let { add(AppText.str(R.string.l10n_0413, it)) }
            videoPlan.error?.let { add(AppText.str(R.string.l10n_0414, it)) }
        }
        val reasons = photoPlan.reasons + videoPlan.reasons
        val allowed = photoPlan.allowed && videoPlan.allowed
        return Summary(
            rows = rows,
            blockedRows = blockedRows,
            blockedFileIds = blockedIds,
            blockedFileCount = blockedIds.size,
            errors = errors,
            reasons = reasons,
            allowed = allowed,
            loading = loading,
        )
    }
}
