package dev.randoteam.shrink.data.jobs

import android.net.Uri
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.AudioCodec
import dev.randoteam.shrink.ConversionPlan
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.LayoutRuleConfig
import dev.randoteam.shrink.LayoutRuleMatch
import dev.randoteam.shrink.MediaEntry
import dev.randoteam.shrink.MediaKind
import dev.randoteam.shrink.OutputLayoutMode
import dev.randoteam.shrink.PhotoCodec
import dev.randoteam.shrink.PhotoConfig
import dev.randoteam.shrink.ThermalConfig
import dev.randoteam.shrink.VideoConfig
import dev.randoteam.shrink.VideoContainer
import dev.randoteam.shrink.VideoEncoder
import org.json.JSONArray
import org.json.JSONObject

/** JSON-сериализация полного `ConversionPlan` для персистентной очереди (G5.4). */
object ConversionPlanJson {
    fun toJson(plan: ConversionPlan): String = JSONObject()
        .put("entries", JSONArray().apply { plan.entries.forEach { put(entryJson(it)) } })
        .put("photo", photoJson(plan.photo))
        .put("video", videoJson(plan.video))
        .put("settings", settingsJson(plan.settings))
        .put("featurePolicies", JSONObject().apply {
            plan.featurePolicies.forEach { (key, value) -> put(key, value.key) }
        })
        .toString()

    fun fromJson(raw: String): ConversionPlan? = try {
        val root = JSONObject(raw)
        val entriesArray = root.getJSONArray("entries")
        val entries = (0 until entriesArray.length()).map { index ->
            entryFromJson(entriesArray.getJSONObject(index))
        }
        if (entries.isEmpty()) return null
        val policiesObj = root.optJSONObject("featurePolicies") ?: JSONObject()
        val policies = buildMap<String, FeaturePolicy> {
            val keys = policiesObj.keys()
            while (keys.hasNext()) {
                val key = keys.next()
                val policy = FeaturePolicy.entries.firstOrNull { it.key == policiesObj.optString(key) }
                    ?: return null
                put(key, policy)
            }
        }
        ConversionPlan(
            entries = entries,
            photo = photoFromJson(root.getJSONObject("photo")),
            video = videoFromJson(root.getJSONObject("video")),
            settings = settingsFromJson(root.getJSONObject("settings")),
            featurePolicies = policies,
        )
    } catch (_: Exception) {
        null
    }

    private fun entryJson(entry: MediaEntry): JSONObject = JSONObject()
        .put("id", entry.id)
        .put("uri", entry.uri.toString())
        .put("kind", entry.kind.name)
        .put("name", entry.name)
        .put("folder", entry.folder)
        .put("bucket", entry.bucket)
        .put("dateMs", entry.dateMs)
        .put("sizeBytes", entry.sizeBytes)
        .put("width", entry.width)
        .put("height", entry.height)
        .put("durationMs", entry.durationMs)
        .put("mime", entry.mime)
        .put("format", entry.format)
        .put("companionUris", JSONArray().apply { entry.companionUris.forEach { put(it) } })

    private fun entryFromJson(obj: JSONObject): MediaEntry {
        val companions = mutableListOf<String>()
        obj.optJSONArray("companionUris")?.let { array ->
            for (i in 0 until array.length()) companions += array.getString(i)
        }
        return MediaEntry(
            id = obj.getLong("id"),
            uri = Uri.parse(obj.getString("uri")),
            kind = MediaKind.valueOf(obj.getString("kind")),
            name = obj.getString("name"),
            folder = obj.optString("folder"),
            bucket = obj.optString("bucket"),
            dateMs = obj.optLong("dateMs"),
            sizeBytes = obj.optLong("sizeBytes"),
            width = obj.optInt("width"),
            height = obj.optInt("height"),
            durationMs = obj.optLong("durationMs"),
            mime = obj.optString("mime"),
            format = obj.optString("format"),
            companionUris = companions,
        )
    }

    private fun photoJson(cfg: PhotoConfig): JSONObject = JSONObject()
        .put("codec", cfg.codec.name)
        .put("lossless", cfg.lossless)
        .put("quality", cfg.quality)
        .put("effort", cfg.effort)
        .put("resizeW", cfg.resizeW)
        .put("resizeH", cfg.resizeH)
        .put("stripMetadata", cfg.stripMetadata)

    private fun photoFromJson(obj: JSONObject): PhotoConfig = PhotoConfig(
        codec = PhotoCodec.valueOf(obj.getString("codec")),
        lossless = obj.optBoolean("lossless"),
        quality = obj.optInt("quality", 90),
        effort = obj.optInt("effort", 7),
        resizeW = obj.optString("resizeW"),
        resizeH = obj.optString("resizeH"),
        stripMetadata = obj.optBoolean("stripMetadata"),
    )

    private fun videoJson(cfg: VideoConfig): JSONObject = JSONObject()
        .put("encoder", cfg.encoder.name)
        .put("container", cfg.container.name)
        .put("crf", cfg.crf)
        .put("useBitrate", cfg.useBitrate)
        .put("bitrateKbps", cfg.bitrateKbps)
        .put("preset", cfg.preset)
        .put("tenBit", cfg.tenBit)
        .put("filmGrain", cfg.filmGrain)
        .put("filmGrainDenoise", cfg.filmGrainDenoise)
        .put("denoise", cfg.denoise)
        .put("sharpen", cfg.sharpen)
        .put("deband", cfg.deband)
        .put("resizeW", cfg.resizeW)
        .put("resizeH", cfg.resizeH)
        .put("audio", cfg.audio.name)
        .put("audioKbps", cfg.audioKbps)

    private fun videoFromJson(obj: JSONObject): VideoConfig = VideoConfig(
        encoder = VideoEncoder.valueOf(obj.getString("encoder")),
        container = VideoContainer.valueOf(obj.getString("container")),
        crf = obj.optInt("crf", 28),
        useBitrate = obj.optBoolean("useBitrate"),
        bitrateKbps = obj.optInt("bitrateKbps", 1500),
        preset = obj.optInt("preset", 6),
        tenBit = obj.optBoolean("tenBit", true),
        filmGrain = obj.optInt("filmGrain", 8),
        filmGrainDenoise = obj.optBoolean("filmGrainDenoise"),
        denoise = obj.optInt("denoise", 1),
        sharpen = obj.optInt("sharpen", 1),
        deband = obj.optBoolean("deband", true),
        resizeW = obj.optString("resizeW"),
        resizeH = obj.optString("resizeH"),
        audio = AudioCodec.valueOf(obj.getString("audio")),
        audioKbps = obj.optInt("audioKbps", 128),
    )

    private fun settingsJson(settings: AppSettings): JSONObject = JSONObject()
        .put("powerMode", settings.powerMode)
        .put("smartPhoto", settings.smartPhoto)
        .put("thermal", JSONObject()
            .put("enabled", settings.thermal.enabled)
            .put("stopC", settings.thermal.stopC)
            .put("resumeOverride", settings.thermal.resumeOverride)
            .put("resumeC", settings.thermal.resumeC))
        .put("darkTheme", settings.darkTheme?.let { if (it) 1 else 0 } ?: -1)
        .put("dynamicColor", settings.dynamicColor)
        .put("chargingOnly", settings.chargingOnly)
        .put("onboardingDone", settings.onboardingDone)
        .put("outputMode", settings.outputMode)
        .put("safTreeUri", settings.safTreeUri ?: JSONObject.NULL)
        .put("layoutMode", settings.layoutMode.key)
        .put("layoutPhotoSubfolder", settings.layoutPhotoSubfolder)
        .put("layoutVideoSubfolder", settings.layoutVideoSubfolder)
        .put("layoutRules", JSONArray().apply {
            settings.layoutRules.forEach { rule ->
                put(JSONObject()
                    .put("match", rule.match.key)
                    .put("key", rule.key)
                    .put("subfolder", rule.subfolder))
            }
        })
        .put("defaultPhotoPolicy", settings.defaultPhotoPolicy.key)

    private fun settingsFromJson(obj: JSONObject): AppSettings {
        val thermal = obj.optJSONObject("thermal") ?: JSONObject()
        val rules = mutableListOf<LayoutRuleConfig>()
        obj.optJSONArray("layoutRules")?.let { array ->
            for (i in 0 until array.length()) {
                val rule = array.optJSONObject(i) ?: continue
                val match = LayoutRuleMatch.entries.firstOrNull { it.key == rule.optString("match") }
                    ?: continue
                rules += LayoutRuleConfig(match, rule.optString("key"), rule.optString("subfolder"))
            }
        }
        val layoutMode = OutputLayoutMode.entries.firstOrNull { it.key == obj.optString("layoutMode") }
            ?: OutputLayoutMode.MIRROR
        val defaultPolicy = FeaturePolicy.entries.firstOrNull { it.key == obj.optString("defaultPhotoPolicy") }
            ?: FeaturePolicy.PRESERVE
        return AppSettings(
            powerMode = obj.optInt("powerMode", 3),
            smartPhoto = obj.optBoolean("smartPhoto", true),
            thermal = ThermalConfig(
                enabled = thermal.optBoolean("enabled"),
                stopC = thermal.optInt("stopC", 45),
                resumeOverride = thermal.optBoolean("resumeOverride"),
                resumeC = thermal.optInt("resumeC", 42),
            ),
            darkTheme = when (obj.optInt("darkTheme", -1)) {
                0 -> false
                1 -> true
                else -> null
            },
            dynamicColor = obj.optBoolean("dynamicColor", true),
            chargingOnly = obj.optBoolean("chargingOnly"),
            onboardingDone = obj.optBoolean("onboardingDone"),
            outputMode = obj.optString("outputMode", "mediastore"),
            safTreeUri = if (obj.isNull("safTreeUri")) null else obj.optString("safTreeUri").takeIf { it.isNotEmpty() },
            layoutMode = layoutMode,
            layoutPhotoSubfolder = obj.optString("layoutPhotoSubfolder", "Photos"),
            layoutVideoSubfolder = obj.optString("layoutVideoSubfolder", "Videos"),
            layoutRules = rules,
            defaultPhotoPolicy = defaultPolicy,
        )
    }
}
