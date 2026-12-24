package dev.randoteam.shrink

import dev.randoteam.shrink.ui.plan.FeatureSummaryViewModel
import dev.randoteam.shrink.ui.plan.PlanViewModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "ru")
class FeatureSummaryViewModelTest {
    private fun entry(
        feature: String,
        present: Int,
        available: Boolean = true,
        compatible: String = "convertible",
        policy: String = "preserve",
        outcome: String = "preserved",
        ids: List<String> = emptyList(),
    ) = CoreBridge.FeaturePlanEntry(feature, "Title $feature", present, 5, compatible, policy, outcome, available, ids)

    @Test
    fun zeroPresentFeatureIsDisabledAndNotBlocking() {
        val plan = CoreBridge.FeaturePlanView(true, listOf(entry("motion", 0, available = false)), emptyList(), null)
        val summary = FeatureSummaryViewModel.summarize(plan, CoreBridge.FeaturePlanView(true, emptyList(), emptyList(), null), emptyMap(), emptyMap(), false)
        val row = summary.rows.single()
        assertFalse(row.switchEnabled)
        assertFalse(row.switchChecked)
        assertFalse(row.blocked)
        assertTrue(row.statusText.contains("не найдено"))
        assertFalse(summary.hasBlocking)
        assertEquals(0, summary.blockedFileCount)
    }

    @Test
    fun incompatiblePreserveBlocksAndCountsUniqueFilesForBanner() {
        val plan = CoreBridge.FeaturePlanView(
            allowed = false,
            entries = listOf(
                entry("motion", 2, compatible = "incompatible", outcome = "blocked", ids = listOf("4", "5")),
                entry("gain_map", 2, compatible = "incompatible", outcome = "blocked", ids = listOf("5", "8")),
            ),
            reasons = listOf("motion_photo incompatible with avif under preserve"),
            error = null,
        )
        val summary = FeatureSummaryViewModel.summarize(plan, CoreBridge.FeaturePlanView(true, emptyList(), emptyList(), null), emptyMap(), emptyMap(), false)
        assertTrue(summary.hasBlocking)
        assertEquals(2, summary.blockedRows.size)
        assertEquals(setOf(4L, 5L, 8L), summary.blockedFileIds)
        assertEquals(3, summary.blockedFileCount)
        assertTrue(summary.incompatibleFilesBanner!!.contains("3 файл"))
        assertEquals(1, summary.reasons.size)
    }

    @Test
    fun policyRemoveUnblocksRowAndSwitchReflectsIt() {
        val policy = mapOf("motion" to FeaturePolicy.REMOVE)
        val plan = CoreBridge.FeaturePlanView(true, listOf(entry("motion", 2, policy = "remove", outcome = "removed", ids = listOf("4", "5"))), emptyList(), null)
        val summary = FeatureSummaryViewModel.summarize(plan, CoreBridge.FeaturePlanView(true, emptyList(), emptyList(), null), policy, emptyMap(), false)
        val row = summary.rows.single()
        assertFalse(row.blocked)
        assertFalse(row.switchChecked)
        assertTrue(row.statusText.contains("удалено"))
        assertFalse(summary.hasBlocking)
    }

    @Test
    fun probeErrorsAndPlanErrorsAreAggregated() {
        val plan = CoreBridge.FeaturePlanView(false, emptyList(), listOf("reason"), "layout failed")
        val summary = FeatureSummaryViewModel.summarize(
            plan,
            CoreBridge.FeaturePlanView(true, emptyList(), emptyList(), null),
            emptyMap(),
            mapOf(7L to "io: denied"),
            loading = true,
        )
        assertTrue(summary.loading)
        assertEquals(2, summary.errors.size)
        assertTrue(summary.errors.any { it.contains("io: denied") })
        assertTrue(summary.errors.any { it.contains("layout failed") })
        assertNotNull(summary.reasons.firstOrNull())
    }

    @Test
    fun planViewModelSeedsDefaultPolicyOnlyForDetectedFeaturesAndResetsLoading() {
        val vm = PlanViewModel()
        vm.beginProbe()
        assertTrue(vm.featuresLoading)
        val results = mapOf(
            1L to CoreBridge.ProbeResult(1L, listOf("motion_photo"), "jpeg", null),
            2L to CoreBridge.ProbeResult(2L, emptyList(), null, "io: Permission denied"),
        )
        vm.applyProbeResults(results, FeaturePolicy.REMOVE)
        assertFalse(vm.featuresLoading)
        assertEquals(FeaturePolicy.REMOVE, vm.featurePolicies["motion_photo"])
        assertEquals(listOf("motion_photo"), vm.features[1L])
        assertEquals(mapOf(2L to "io: Permission denied"), vm.probeErrors)
        vm.setPolicy("motion_photo", FeaturePolicy.PRESERVE)
        assertEquals(FeaturePolicy.PRESERVE, vm.featurePolicies["motion_photo"])
        // Повторный probe не перезаписывает явный выбор пользователя.
        vm.applyProbeResults(results, FeaturePolicy.REMOVE)
        assertEquals(FeaturePolicy.PRESERVE, vm.featurePolicies["motion_photo"])
        vm.removePolicies(listOf("motion_photo", "gain_map"))
        assertEquals(FeaturePolicy.REMOVE, vm.featurePolicies["motion_photo"])
        assertEquals(FeaturePolicy.REMOVE, vm.featurePolicies["gain_map"])
    }
    @Test
    fun planViewModelTracksProbeProgressCancelRetryAndPartialResults() {
        val vm = PlanViewModel()
        vm.beginProbe(3)
        assertTrue(vm.featuresLoading)
        assertFalse(vm.probeCancelled)
        assertEquals(0, vm.probeDone)
        assertEquals(3, vm.probeTotal)
        vm.updateProbeProgress(1, 3)
        assertEquals(1, vm.probeDone)
        assertEquals(3, vm.probeTotal)
        val tick = vm.probeRetryTick
        vm.cancelProbe()
        assertTrue(vm.probeCancelled)
        assertFalse(vm.featuresLoading)
        assertTrue(vm.isProbeCancelled())
        // Частичный результат после отмены не меняет флаг отмены и не запускает анализ снова.
        vm.applyProbeResults(
            mapOf(1L to CoreBridge.ProbeResult(1L, listOf("icc_profile"), "jpeg", null)),
            FeaturePolicy.REMOVE,
        )
        assertEquals(mapOf(1L to listOf("icc_profile")), vm.features)
        assertTrue(vm.probeCancelled)
        assertEquals(1, vm.probeDone)
        vm.retryProbe()
        assertEquals(tick + 1, vm.probeRetryTick)
        vm.beginProbe(2)
        assertFalse(vm.probeCancelled)
        assertFalse(vm.isProbeCancelled())
        assertEquals(0, vm.probeDone)
        assertEquals(2, vm.probeTotal)
        vm.updateProbeProgress(2, 2)
        vm.applyProbeResults(
            mapOf(2L to CoreBridge.ProbeResult(2L, listOf("gps_location"), null, null)),
            FeaturePolicy.PRESERVE,
        )
        assertFalse(vm.featuresLoading)
        assertEquals(2, vm.probeDone)
        assertEquals(1, vm.features.size)
    }
}
