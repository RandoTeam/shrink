package dev.randoteam.shrink.ui.plan

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.VideoConfig
import java.util.concurrent.atomic.AtomicBoolean

/** Состояние экрана плана (шаги 35/36): настройки конвертации, дополнения и политики. */
class PlanViewModel {
    var photoCfg by mutableStateOf(PhotoConfig())
    var videoCfg by mutableStateOf(VideoConfig())
    var featurePolicies by mutableStateOf<Map<String, FeaturePolicy>>(emptyMap())
    var features by mutableStateOf<Map<Long, List<String>>>(emptyMap())
    var probeErrors by mutableStateOf<Map<Long, String>>(emptyMap())
    var featuresLoading by mutableStateOf(false)
    var probeDone by mutableIntStateOf(0)
    var probeTotal by mutableIntStateOf(0)
    var probeCancelled by mutableStateOf(false)
    var probeRetryTick by mutableIntStateOf(0)
    private val probeCancel = AtomicBoolean(false)

    fun applyProbeResults(
        results: Map<Long, CoreBridge.ProbeResult>,
        defaultPolicy: FeaturePolicy,
    ) {
        features = results.mapValues { (_, result) -> result.features }
        probeErrors = results.mapNotNull { (id, result) -> result.error?.let { id to it } }.toMap()
        val detected = results.values.flatMap { it.features }.toSet()
        val missing = detected.filterNot { featurePolicies.containsKey(it) }
        if (missing.isNotEmpty()) {
            featurePolicies = featurePolicies + missing.associateWith { defaultPolicy }
        }
        if (!probeCancelled && probeTotal > 0) probeDone = probeTotal
        featuresLoading = false
    }

    fun updateProbeProgress(done: Int, total: Int) {
        probeDone = done.coerceIn(0, total.coerceAtLeast(done))
        probeTotal = total.coerceAtLeast(0)
    }

    fun isProbeCancelled(): Boolean = probeCancel.get()

    fun cancelProbe() {
        probeCancel.set(true)
        probeCancelled = true
        featuresLoading = false
    }

    fun retryProbe() {
        probeRetryTick++
    }

    fun setPolicy(feature: String, policy: FeaturePolicy) {
        featurePolicies = featurePolicies + (feature to policy)
    }

    fun removePolicies(features: Collection<String>) {
        if (features.isEmpty()) return
        featurePolicies = featurePolicies + features.associateWith { FeaturePolicy.REMOVE }
    }

    fun beginProbe(total: Int = 0) {
        probeCancel.set(false)
        probeCancelled = false
        probeDone = 0
        probeTotal = total.coerceAtLeast(0)
        featuresLoading = true
    }
}
