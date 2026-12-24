package dev.randoteam.shrink

import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.mutableStateOf

data class ItemSnapshot(
    val entry: MediaEntry,
    val state: String = "pending", // pending, running, paused, succeeded, failed, cancelled, interrupted
    val percent: Int = 0,
    val error: String? = null,
    val outputUri: String? = null,
    val outputBytes: Long = 0,
)

data class ConversionSnapshot(
    val running: Boolean = false,
    val finished: Boolean = false,
    val overallPercent: Int = 0,
    val activeWorkers: Int = 0,
    val userPaused: Boolean = false,
    val thermalHold: Boolean = false,
    val tempTenths: Int? = null,
    val tempNote: String? = null,
    val stopC: Int = 45,
    val resumeC: Int = 42,
    val workers: Int = 1,
    val limitReason: String = "",
    val message: String = "",
    val items: List<ItemSnapshot> = emptyList(),
    val savedBytes: Long = 0,
    val beforeBytes: Long = 0,
    val succeeded: Int = 0,
    val failed: Int = 0,
    val cancelled: Int = 0,
    val queuedJobs: Int = 0,
)

data class ConversionPlan(
    val entries: List<MediaEntry>,
    val photo: PhotoConfig,
    val video: VideoConfig,
    val settings: AppSettings,
    val featurePolicies: Map<String, FeaturePolicy>,
)

object ConversionState {
    var plan: ConversionPlan? = null
    val state = mutableStateOf(ConversionSnapshot())
    private val main = Handler(Looper.getMainLooper())

    fun set(transform: (ConversionSnapshot) -> ConversionSnapshot) {
        main.post {
            state.value = transform(state.value)
        }
    }

    fun reset(plan: ConversionPlan) {
        val snap = ConversionSnapshot(
            items = plan.entries.map { ItemSnapshot(it) },
            beforeBytes = plan.entries.sumOf { it.sizeBytes },
            stopC = plan.settings.thermal.stopC,
            resumeC = CoreBridge.thermalStatus(plan.settings.thermal).resumeCelsius,
            workers = 1,
        )
        main.post { state.value = snap }
    }
}
