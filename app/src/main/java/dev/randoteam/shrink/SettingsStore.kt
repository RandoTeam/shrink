package dev.randoteam.shrink

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

object SettingsStore {
    private const val PREFS = "shrink_prefs"

    fun load(context: Context): AppSettings {
        val p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val dark = when (p.getInt("dark_theme", -1)) {
            0 -> false
            1 -> true
            else -> null
        }
        return AppSettings(
            powerMode = p.getInt("power_mode", 3).coerceIn(1, 5),
            smartPhoto = p.getBoolean("smart_photo", true),
            thermal = ThermalConfig(
                enabled = p.getBoolean("thermal_enabled", false),
                stopC = p.getInt("thermal_stop", 45).coerceIn(30, 50),
                resumeOverride = p.getBoolean("thermal_resume_override", false),
                resumeC = p.getInt("thermal_resume", 42).coerceIn(30, 50),
            ),
            darkTheme = dark,
            dynamicColor = p.getBoolean("dynamic_color", true),
            chargingOnly = p.getBoolean("charging_only", false),
            onboardingDone = p.getBoolean("onboarding_done", false),
            outputMode = p.getString("output_mode", "mediastore") ?: "mediastore",
            safTreeUri = p.getString("saf_tree_uri", null),
            layoutMode = OutputLayoutMode.entries.firstOrNull { it.key == p.getString("layout_mode", "mirror") } ?: OutputLayoutMode.MIRROR,
            layoutPhotoSubfolder = p.getString("layout_photo_subfolder", "Photos") ?: "Photos",
            layoutVideoSubfolder = p.getString("layout_video_subfolder", "Videos") ?: "Videos",
            layoutRules = parseRules(p.getString("layout_rules", "[]") ?: "[]"),
            defaultPhotoPolicy = if (p.getString("default_photo_policy", "preserve") == "remove") FeaturePolicy.REMOVE else FeaturePolicy.PRESERVE,
        )
    }

    fun save(context: Context, settings: AppSettings) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putInt("power_mode", settings.powerMode)
            .putBoolean("smart_photo", settings.smartPhoto)
            .putBoolean("thermal_enabled", settings.thermal.enabled)
            .putInt("thermal_stop", settings.thermal.stopC)
            .putBoolean("thermal_resume_override", settings.thermal.resumeOverride)
            .putInt("thermal_resume", settings.thermal.resumeC)
            .putInt("dark_theme", when (settings.darkTheme) { false -> 0; true -> 1; null -> -1 })
            .putBoolean("dynamic_color", settings.dynamicColor)
            .putBoolean("charging_only", settings.chargingOnly)
            .putBoolean("onboarding_done", settings.onboardingDone)
            .putString("output_mode", settings.outputMode)
            .putString("saf_tree_uri", settings.safTreeUri)
            .putString("layout_mode", settings.layoutMode.key)
            .putString("layout_photo_subfolder", settings.layoutPhotoSubfolder)
            .putString("layout_video_subfolder", settings.layoutVideoSubfolder)
            .putString("layout_rules", rulesToJson(settings.layoutRules))
            .putString("default_photo_policy", settings.defaultPhotoPolicy.key)
            .apply()
    }

    private fun rulesToJson(rules: List<LayoutRuleConfig>): String {
        val array = JSONArray()
        rules.forEach { rule ->
            array.put(
                JSONObject()
                    .put("match", rule.match.key)
                    .put("key", rule.key)
                    .put("subfolder", rule.subfolder),
            )
        }
        return array.toString()
    }

    private fun parseRules(raw: String): List<LayoutRuleConfig> = try {
        val array = JSONArray(raw)
        (0 until array.length()).mapNotNull { i ->
            val o = array.optJSONObject(i) ?: return@mapNotNull null
            val match = LayoutRuleMatch.entries.firstOrNull { it.key == o.optString("match") } ?: return@mapNotNull null
            LayoutRuleConfig(match, o.optString("key"), o.optString("subfolder"))
        }
    } catch (_: Exception) {
        emptyList()
    }
}
