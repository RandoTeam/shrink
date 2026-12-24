package dev.randoteam.shrink

import android.content.Context
import android.net.Uri
import android.os.Build
import dev.randoteam.shrink.core.FfiException
import dev.randoteam.shrink.data.soc.SocInfoReader
import dev.randoteam.shrink.core.ProgressListener
import dev.randoteam.shrink.core.cancelJob as ffiCancelJob
import dev.randoteam.shrink.core.clearIndex as ffiClearIndex
import dev.randoteam.shrink.core.compareMetrics as ffiCompareMetrics
import dev.randoteam.shrink.core.indexStats as ffiIndexStats
import dev.randoteam.shrink.core.ingestMedia as ffiIngestMedia
import dev.randoteam.shrink.core.querySelection as ffiQuerySelection
import dev.randoteam.shrink.core.clearProgressListener as ffiClearProgressListener
import dev.randoteam.shrink.core.jobSnapshot as ffiJobSnapshot
import dev.randoteam.shrink.core.pauseJob as ffiPauseJob
import dev.randoteam.shrink.core.resumeJob as ffiResumeJob
import dev.randoteam.shrink.core.setPowerMode as ffiSetPowerMode
import dev.randoteam.shrink.core.setProgressListener as ffiSetProgressListener
import dev.randoteam.shrink.core.startJob as ffiStartJob
import dev.randoteam.shrink.core.photoFlow as ffiPhotoFlow
import dev.randoteam.shrink.core.estimatePhoto as ffiEstimatePhoto
import dev.randoteam.shrink.core.estimateVideo as ffiEstimateVideo
import dev.randoteam.shrink.core.calibrationInfo as ffiCalibrationInfo
import dev.randoteam.shrink.core.clearCalibration as ffiClearCalibration
import dev.randoteam.shrink.core.loadCalibration as ffiLoadCalibration
import dev.randoteam.shrink.core.planLayout as ffiPlanLayout
import dev.randoteam.shrink.core.powerThreads as ffiPowerThreads
import dev.randoteam.shrink.core.probeFeatures as ffiProbeFeatures
import dev.randoteam.shrink.core.resolvePhotoFeatures as ffiResolvePhotoFeatures
import dev.randoteam.shrink.core.resolveSocProfile as ffiResolveSocProfile
import dev.randoteam.shrink.core.resolveVideoFeatures as ffiResolveVideoFeatures
import dev.randoteam.shrink.core.setThermalPolicy as ffiSetThermalPolicy
import dev.randoteam.shrink.core.thermalEvent as ffiThermalEvent
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Единый мост Kotlin UI/сервиса к бизнес-правилам Rust-ядра (`shrink-ffi`).
 * Здесь только сериализация/десериализация JSON-контракта и Android-обвязка
 * (URI/fd/копирование во временный файл); формулы, пороги, совместимость и
 * раскладка вычисляются в Rust (шаг 25.1).
 */
object CoreBridge {
    data class ThermalStatus(val valid: Boolean, val resumeCelsius: Int, val error: String?)

    data class CalibrationStatus(
        val calibrated: Boolean,
        val samples: Int,
        val source: String?,
        val error: String?,
    )

    data class ThermalEventResult(
        val decision: String,
        val paused: Boolean,
        val resumeCelsius: Int,
        val error: String?,
    )

    data class SocLevel(
        val mode: String,
        val powerMode: Int,
        val threads: Int,
        val photoCores: List<Int>,
        val videoCores: List<Int>,
    )

    data class SocResolution(
        val profile: SocProfile,
        val profileKey: String,
        val displayName: String = AppText.str(R.string.l10n_0043),
        val recommendedPowerMode: Int = 3,
        val maxPhotoWorkers: Int = 4,
        val isBigLittle: Boolean = false,
        val threadLevels: List<SocLevel> = emptyList(),
        val maxFreqKhz: List<Int> = emptyList(),
        val capacities: List<Int> = emptyList(),
        val onlineCores: Int? = null,
        val notes: List<String> = emptyList(),
        val error: String? = null,
    )

    data class EstimateTotals(
        val low: Long,
        val expected: Long,
        val high: Long,
        val error: String?,
    )

    data class FeaturePlanEntry(
        val feature: String,
        val title: String,
        val present: Int,
        val total: Int,
        val compatible: String,
        val policy: String,
        val outcome: String,
        val available: Boolean,
        val affectedFileIds: List<String>,
    )

    data class FeaturePlanView(
        val allowed: Boolean,
        val entries: List<FeaturePlanEntry>,
        val reasons: List<String>,
        val error: String?,
    )

    data class LayoutRow(
        val mediaId: String,
        val relativePath: String,
        val fileName: String,
        val targetFolder: String,
    )

    data class LayoutFolder(
        val path: String,
        val depth: Int,
        val fileCount: Int,
        val sourceBytes: Long,
    )

    data class LayoutPlanView(
        val entries: List<LayoutRow>,
        val error: String?,
        val folders: List<LayoutFolder> = emptyList(),
    )

    data class SelectionResult(
        val ids: List<Long>,
        val stats: SelectionStats,
        val error: String?,
    )

    data class MetricsResult(
        val width: Int = 0,
        val height: Int = 0,
        val psnrDb: Double? = null,
        val ssim: Double = 0.0,
        val meanAbsDiff: Double = 0.0,
        val identical: Boolean = false,
        val comparedPixels: Long = 0L,
        val error: String? = null,
    )

    data class ProbeResult(
        val mediaId: Long,
        val features: List<String>,
        val format: String?,
        val error: String?,
    )

    data class StartedJob(val jobId: String, val flowWorkers: Int, val error: String?)

    data class JobControlResult(val ok: Boolean, val payload: JSONObject?, val error: String?)

    private fun errorMessage(error: Throwable): String = when (error) {
        is FfiException.Failure -> "${error.code}: ${error.detail}"
        else -> error.message ?: error.javaClass.simpleName
    }

    private fun mediaKind(entry: MediaEntry): String = if (entry.kind == MediaKind.PHOTO) "photo" else "video"

    private fun mediaItem(entry: MediaEntry, features: List<String> = emptyList()): JSONObject {
        val array = JSONArray()
        features.forEach { array.put(it) }
        return JSONObject()
            .put("id", entry.id.toString())
            .put("uri", entry.uri.toString())
            .put("kind", mediaKind(entry))
            .put("display_name", entry.name)
            .put("folder", entry.folder)
            .put("bucket", entry.bucket)
            .put("capture_date_ms", entry.dateMs)
            .put("date_added_ms", entry.dateMs)
            .put("size_bytes", entry.sizeBytes)
            .put("width", entry.width)
            .put("height", entry.height)
            .put("duration_ms", entry.durationMs)
            .put("mime", entry.mime)
            .put("format", entry.format)
            .put("features", array)
    }

    private fun itemsArray(entries: List<MediaEntry>, features: Map<Long, List<String>> = emptyMap()): JSONArray {
        val array = JSONArray()
        entries.forEach { array.put(mediaItem(it, features[it.id] ?: emptyList())) }
        return array
    }

    private fun resizeJson(widthText: String, heightText: String): JSONObject {
        val width = widthText.toIntOrNull()?.takeIf { it > 0 }
        val height = heightText.toIntOrNull()?.takeIf { it > 0 }
        return JSONObject()
            .put("width", width ?: JSONObject.NULL)
            .put("height", height ?: JSONObject.NULL)
    }

    private fun policiesJson(policies: Map<String, FeaturePolicy>): JSONObject {
        val obj = JSONObject()
        policies.forEach { (key, policy) -> obj.put(key, policy.key) }
        return obj
    }

    fun photoSettingsJson(cfg: PhotoConfig, policies: Map<String, FeaturePolicy> = emptyMap()): JSONObject =
        JSONObject()
            .put("codec", cfg.codec.name.lowercase())
            .put("lossless", cfg.lossless)
            .put("quality", cfg.quality)
            .put("effort", cfg.effort)
            .put("resize", resizeJson(cfg.resizeW, cfg.resizeH))
            .put("strip_gps", false)
            .put("strip_metadata", cfg.stripMetadata)
            .put("feature_policies", policiesJson(policies))

    fun videoSettingsJson(cfg: VideoConfig, policies: Map<String, FeaturePolicy> = emptyMap()): JSONObject {
        val rate = if (cfg.useBitrate) {
            JSONObject().put("mode", "target_bitrate").put("kbps", cfg.bitrateKbps)
        } else {
            JSONObject().put("mode", "crf").put("crf", cfg.crf)
        }
        return JSONObject()
            .put("encoder", cfg.encoder.name.lowercase())
            .put("container", cfg.container.name.lowercase())
            .put("rate", rate)
            .put("preset", cfg.preset)
            .put("bit_depth", if (cfg.tenBit) "ten" else "eight")
            .put("film_grain", cfg.filmGrain)
            .put("film_grain_denoise", cfg.filmGrainDenoise)
            .put("denoise", cfg.denoise)
            .put("sharpen", cfg.sharpen)
            .put("deband", cfg.deband)
            .put("resize", resizeJson(cfg.resizeW, cfg.resizeH))
            .put("audio", JSONObject().put("codec", cfg.audio.name.lowercase()).put("bitrate_kbps", cfg.audioKbps))
            .put("feature_policies", policiesJson(policies))
    }

    fun thermalPolicyJson(cfg: ThermalConfig, enabledOverride: Boolean? = null): JSONObject =
        JSONObject()
            .put("enabled", enabledOverride ?: cfg.enabled)
            .put("stop_celsius", cfg.stopC)
            .put("resume_override_enabled", cfg.resumeOverride)
            .put("resume_celsius", cfg.resumeC)

    fun powerThreads(mode: Int, cores: Int): Int = try {
        ffiPowerThreads(mode.toUByte(), cores.coerceAtLeast(1).toUInt()).toInt()
    } catch (_: Exception) {
        1
    }

    fun thermalStatus(cfg: ThermalConfig): ThermalStatus = try {
        val result = JSONObject(ffiSetThermalPolicy(thermalPolicyJson(cfg).toString()))
        ThermalStatus(true, result.getInt("effective_resume_celsius"), null)
    } catch (e: Exception) {
        ThermalStatus(false, 0, errorMessage(e))
    }

    private fun parseCalibrationStatus(raw: String, source: String?): CalibrationStatus = try {
        val result = JSONObject(raw)
        CalibrationStatus(
            calibrated = result.optBoolean("calibrated", false),
            samples = result.optInt("samples", 0),
            source = source,
            error = null,
        )
    } catch (e: Exception) {
        CalibrationStatus(false, 0, source, errorMessage(e))
    }

    fun calibrationStatus(): CalibrationStatus = try {
        parseCalibrationStatus(ffiCalibrationInfo(), null)
    } catch (e: Exception) {
        CalibrationStatus(false, 0, null, errorMessage(e))
    }

    /** Загружает calibration JSON (отчёт `CalibrationReport` или `Calibration`) в FFI-ядро. */
    fun loadCalibrationJson(rawJson: String, source: String? = null): CalibrationStatus = try {
        parseCalibrationStatus(ffiLoadCalibration(rawJson), source)
    } catch (e: Exception) {
        CalibrationStatus(false, 0, source, errorMessage(e))
    }

    /**
     * Загружает встроенный asset `estimate-calibration.json` (G5.3). При отсутствии/ошибке
     * возвращает `calibrated=false` + причину — ядро остаётся на дефолтной эвристике.
     */
    fun loadCalibrationAsset(context: Context): CalibrationStatus {
        val raw = try {
            context.assets.open("estimate-calibration.json").bufferedReader().use { it.readText() }
        } catch (e: Exception) {
            return CalibrationStatus(false, 0, "asset:estimate-calibration.json", errorMessage(e))
        }
        return loadCalibrationJson(raw, "asset:estimate-calibration.json")
    }

    fun clearCalibration(): CalibrationStatus = try {
        parseCalibrationStatus(ffiClearCalibration(), null)
    } catch (e: Exception) {
        CalibrationStatus(false, 0, null, errorMessage(e))
    }

    /** Новый запуск задания: сбрасывает залипшую температурную паузу в Rust, затем применяет политику. */
    fun resetThermalPolicy(cfg: ThermalConfig): ThermalStatus {
        try {
            ffiSetThermalPolicy(thermalPolicyJson(cfg, enabledOverride = false).toString())
        } catch (_: Exception) {
        }
        return thermalStatus(cfg)
    }

    fun thermalEvent(tempTenths: Int): ThermalEventResult = try {
        val result = JSONObject(ffiThermalEvent(tempTenths))
        ThermalEventResult(
            decision = result.getString("decision"),
            paused = result.getBoolean("thermal_paused"),
            resumeCelsius = result.getInt("effective_resume_celsius"),
            error = null,
        )
    } catch (e: Exception) {
        ThermalEventResult("stay", false, 0, errorMessage(e))
    }

    private fun powerModeKey(mode: Int): String = when (mode) {
        1 -> "economy"
        2 -> "light"
        4 -> "fast"
        5 -> "maximum"
        else -> "balanced"
    }

    fun socProfileKey(profile: SocProfile): String = when (profile) {
        SocProfile.SNAPDRAGON_8_ELITE -> "snapdragon8_elite"
        SocProfile.SNAPDRAGON_8_GEN_3 -> "snapdragon8_gen3"
        SocProfile.GENERIC -> "generic"
    }

    private fun parseSocProfile(key: String): SocProfile = when (key) {
        "snapdragon8_elite" -> SocProfile.SNAPDRAGON_8_ELITE
        "snapdragon8_gen3" -> SocProfile.SNAPDRAGON_8_GEN_3
        else -> SocProfile.GENERIC
    }

    private fun intArray(array: JSONArray?): List<Int> {
        if (array == null) return emptyList()
        val out = mutableListOf<Int>()
        for (i in 0 until array.length()) out += array.optInt(i)
        return out
    }

    private fun intArrayOf(values: List<Int>): JSONArray {
        val array = JSONArray()
        values.forEach { array.put(it) }
        return array
    }

    private fun powerModeFromKey(key: String): Int = when (key) {
        "economy" -> 1
        "light" -> 2
        "fast" -> 4
        "maximum" -> 5
        else -> 3
    }

    private fun socInfoJson(observations: SocInfoReader.Observations): JSONObject {
        val socModel = runCatching { Build.SOC_MODEL }.getOrNull().orEmpty()
        return JSONObject()
            .put("soc_model", socModel)
            .put("hardware", Build.HARDWARE.orEmpty())
            .put("board", Build.BOARD.orEmpty())
            .put("manufacturer", Build.MANUFACTURER.orEmpty())
            .put("logical_cores", Runtime.getRuntime().availableProcessors().coerceAtLeast(1))
            .put("max_freq_khz", intArrayOf(observations.maxFreqKhz))
            .put("capacities", intArrayOf(observations.capacities))
    }

    fun resolveSoc(): SocResolution {
        val observations = SocInfoReader.read()
        return try {
            val result = JSONObject(ffiResolveSocProfile(socInfoJson(observations).toString()))
            val key = result.getString("profile")
            val tuning = result.optJSONObject("tuning")
            val levels = mutableListOf<SocLevel>()
            result.optJSONObject("thread_plan")?.optJSONArray("levels")?.let { array ->
                for (i in 0 until array.length()) {
                    val o = array.getJSONObject(i)
                    val mode = o.optString("mode", "balanced")
                    levels += SocLevel(
                        mode = mode,
                        powerMode = powerModeFromKey(mode),
                        threads = o.optInt("threads"),
                        photoCores = intArray(o.optJSONArray("photo_cores")),
                        videoCores = intArray(o.optJSONArray("video_cores")),
                    )
                }
            }
            val info = result.optJSONObject("info")
            SocResolution(
                profile = parseSocProfile(key),
                profileKey = key,
                displayName = tuning?.optString("display_name")?.takeIf { it.isNotBlank() } ?: key,
                recommendedPowerMode = powerModeFromKey(tuning?.optString("recommended_power_mode") ?: "balanced"),
                maxPhotoWorkers = tuning?.optInt("max_photo_workers") ?: 4,
                isBigLittle = tuning?.optBoolean("is_big_little", false) ?: false,
                threadLevels = levels,
                maxFreqKhz = intArray(info?.optJSONArray("max_freq_khz")),
                capacities = intArray(info?.optJSONArray("capacities")),
                onlineCores = observations.onlineCount,
                notes = observations.notes,
                error = null,
            )
        } catch (e: Exception) {
            SocResolution(
                profile = SocProfile.GENERIC,
                profileKey = "generic",
                onlineCores = observations.onlineCount,
                notes = observations.notes,
                error = errorMessage(e),
            )
        }
    }

    private fun photoFlowInputJson(
        settings: AppSettings,
        cores: Int,
        availRam: Long?,
        tempTenths: Int?,
        queuedPhotos: Int,
        maxPixels: Long,
        profile: SocProfile,
        thermalPaused: Boolean,
    ): JSONObject = JSONObject()
        .put("smart_enabled", settings.smartPhoto)
        .put("power_mode", powerModeKey(settings.powerMode))
        .put("logical_cores", cores.coerceAtLeast(1))
        .put("available_ram_bytes", availRam ?: JSONObject.NULL)
        .put("current_temp_tenths", tempTenths ?: JSONObject.NULL)
        .put("thermal_policy", thermalPolicyJson(settings.thermal))
        .put("thermal_paused", thermalPaused)
        .put("soc_profile", socProfileKey(profile))
        .put("queued_photos", queuedPhotos)
        .put("worker_cost", JSONObject().put("pixels", maxPixels))

    fun photoFlow(
        settings: AppSettings,
        cores: Int,
        availRam: Long?,
        tempTenths: Int?,
        queuedPhotos: Int,
        maxPixels: Long,
        photo: PhotoConfig,
        profile: SocProfile,
        thermalPaused: Boolean,
    ): FlowDecision {
        val input = photoFlowInputJson(
            settings, cores, availRam, tempTenths, queuedPhotos, maxPixels, profile, thermalPaused,
        )
        return try {
            val result = JSONObject(ffiPhotoFlow(input.toString()))
            FlowDecision(
                workers = result.getInt("workers"),
                threadsPerWorker = result.getInt("threads_per_worker"),
                cpuLimit = result.getInt("cpu_limit"),
                ramLimit = result.getInt("ram_limit"),
                tempLimit = result.getInt("temp_limit"),
                socLimit = result.getInt("soc_limit"),
                queueLimit = result.getInt("queue_limit"),
                limiting = result.optString("limiting_factor"),
                reason = result.optString("reason"),
            )
        } catch (e: Exception) {
            FlowDecision(1, 1, 1, 1, 1, 1, 0, "error", AppText.str(R.string.l10n_0044, errorMessage(e)))
        }
    }

    fun estimateSelection(
        photos: List<MediaEntry>,
        videos: List<MediaEntry>,
        photoCfg: PhotoConfig,
        videoCfg: VideoConfig,
        policies: Map<String, FeaturePolicy> = emptyMap(),
    ): EstimateTotals = try {
        var low = 0L
        var expected = 0L
        var high = 0L
        if (photos.isNotEmpty()) {
            val request = JSONObject()
                .put("items", itemsArray(photos))
                .put("settings", photoSettingsJson(photoCfg, policies))
            val result = JSONObject(ffiEstimatePhoto(request.toString()))
            low += result.getLong("total_low_bytes")
            expected += result.getLong("total_expected_bytes")
            high += result.getLong("total_high_bytes")
        }
        if (videos.isNotEmpty()) {
            val request = JSONObject()
                .put("items", itemsArray(videos))
                .put("settings", videoSettingsJson(videoCfg, policies))
            val result = JSONObject(ffiEstimateVideo(request.toString()))
            low += result.getLong("total_low_bytes")
            expected += result.getLong("total_expected_bytes")
            high += result.getLong("total_high_bytes")
        }
        EstimateTotals(low, expected, high, null)
    } catch (e: Exception) {
        EstimateTotals(0, 0, 0, errorMessage(e))
    }

    private fun parseFeaturePlan(root: JSONObject): FeaturePlanView {
        val entries = mutableListOf<FeaturePlanEntry>()
        root.optJSONArray("entries")?.let { array ->
            for (i in 0 until array.length()) {
                val o = array.getJSONObject(i)
                val affected = mutableListOf<String>()
                o.optJSONArray("affected_file_ids")?.let { ids ->
                    for (j in 0 until ids.length()) affected += ids.getString(j)
                }
                entries += FeaturePlanEntry(
                    feature = o.getString("feature"),
                    title = o.getString("title"),
                    present = o.optInt("present_count"),
                    total = o.optInt("total_count"),
                    compatible = o.optString("compat"),
                    policy = o.optString("policy"),
                    outcome = o.optString("outcome"),
                    available = o.optBoolean("available"),
                    affectedFileIds = affected,
                )
            }
        }
        val reasons = mutableListOf<String>()
        root.optJSONArray("reasons")?.let { array ->
            for (i in 0 until array.length()) reasons += array.getString(i)
        }
        return FeaturePlanView(root.optBoolean("allowed", false), entries, reasons, null)
    }

    fun photoFeaturePlan(
        entries: List<MediaEntry>,
        features: Map<Long, List<String>>,
        photoCfg: PhotoConfig,
        policies: Map<String, FeaturePolicy>,
    ): FeaturePlanView {
        if (entries.isEmpty()) return FeaturePlanView(true, emptyList(), emptyList(), null)
        return try {
            val request = JSONObject()
                .put("items", itemsArray(entries, features))
                .put("settings", photoSettingsJson(photoCfg, policies))
            parseFeaturePlan(JSONObject(ffiResolvePhotoFeatures(request.toString())))
        } catch (e: Exception) {
            FeaturePlanView(false, emptyList(), emptyList(), errorMessage(e))
        }
    }

    fun videoFeaturePlan(
        entries: List<MediaEntry>,
        features: Map<Long, List<String>>,
        videoCfg: VideoConfig,
        policies: Map<String, FeaturePolicy>,
    ): FeaturePlanView {
        if (entries.isEmpty()) return FeaturePlanView(true, emptyList(), emptyList(), null)
        return try {
            val request = JSONObject()
                .put("items", itemsArray(entries, features))
                .put("settings", videoSettingsJson(videoCfg, policies))
            parseFeaturePlan(JSONObject(ffiResolveVideoFeatures(request.toString())))
        } catch (e: Exception) {
            FeaturePlanView(false, emptyList(), emptyList(), errorMessage(e))
        }
    }

    private fun layoutConfigJson(
        mode: OutputLayoutMode,
        photoSubfolder: String,
        videoSubfolder: String,
        rules: List<LayoutRuleConfig>,
    ): JSONObject = when (mode) {
        OutputLayoutMode.MIRROR -> JSONObject().put("policy", "mirror_source")
        OutputLayoutMode.FLAT -> JSONObject().put("policy", "flat")
        OutputLayoutMode.BY_TYPE -> JSONObject()
            .put("policy", "by_media_type")
            .put("photo_subfolder", photoSubfolder.ifBlank { "Photos" })
            .put("video_subfolder", videoSubfolder.ifBlank { "Videos" })
        OutputLayoutMode.CUSTOM -> {
            val array = JSONArray()
            rules.forEach { rule ->
                val obj = JSONObject().put("match", rule.match.key).put("subfolder", rule.subfolder)
                when (rule.match) {
                    LayoutRuleMatch.FILE -> obj.put("media_id", rule.key)
                    LayoutRuleMatch.FOLDER -> obj.put("source_folder", rule.key)
                    LayoutRuleMatch.MEDIA_TYPE -> obj.put("kind", if (rule.key == "video") "video" else "photo")
                }
                array.put(obj)
            }
            JSONObject().put("policy", "custom_rules").put("rules", array)
        }
    }

    fun layoutPlan(
        entries: List<MediaEntry>,
        photoCfg: PhotoConfig,
        videoCfg: VideoConfig,
        layoutMode: OutputLayoutMode = OutputLayoutMode.MIRROR,
        photoSubfolder: String = "Photos",
        videoSubfolder: String = "Videos",
        rules: List<LayoutRuleConfig> = emptyList(),
        existingPaths: List<String> = emptyList(),
    ): LayoutPlanView = try {
        val existing = JSONArray()
        existingPaths.forEach { existing.put(it) }
        val request = JSONObject()
            .put("items", itemsArray(entries))
            .put("layout", layoutConfigJson(layoutMode, photoSubfolder, videoSubfolder, rules))
            .put("photo_extension", photoCfg.codec.ext)
            .put("video_extension", videoCfg.container.ext)
            .put("existing_paths", existing)
        val result = JSONObject(ffiPlanLayout(request.toString()))
        val rows = mutableListOf<LayoutRow>()
        result.optJSONArray("entries")?.let { array ->
            for (i in 0 until array.length()) {
                val o = array.getJSONObject(i)
                rows += LayoutRow(
                    mediaId = o.getString("media_id"),
                    relativePath = o.getString("relative_path"),
                    fileName = o.getString("file_name"),
                    targetFolder = o.getString("target_folder"),
                )
            }
        }
        val folders = mutableListOf<LayoutFolder>()
        result.optJSONArray("folders")?.let { array ->
            for (i in 0 until array.length()) {
                val o = array.getJSONObject(i)
                folders += LayoutFolder(
                    path = o.optString("path"),
                    depth = o.optInt("depth"),
                    fileCount = o.optInt("file_count"),
                    sourceBytes = o.optLong("source_bytes"),
                )
            }
        }
        LayoutPlanView(entries = rows, error = null, folders = folders)
    } catch (e: Exception) {
        LayoutPlanView(entries = emptyList(), error = errorMessage(e), folders = emptyList())
    }

    /** Запрос `query_selection` с разбором id и статистики; фильтрация и агрегаты — в Rust. */
    fun compareMetrics(
        inputA: String,
        inputB: String,
        kind: String,
        ffmpegPath: String,
        width: Int? = null,
        height: Int? = null,
        maxDim: Int = 640,
    ): MetricsResult = try {
        val request = JSONObject()
            .put("ffmpeg_path", ffmpegPath)
            .put("input_a", inputA)
            .put("input_b", inputB)
            .put("kind", kind)
            .put("max_dim", maxDim.coerceIn(64, 2048))
        if (width != null && height != null && width > 0 && height > 0) {
            request.put("width", width).put("height", height)
        }
        val result = JSONObject(ffiCompareMetrics(request.toString()))
        MetricsResult(
            width = result.optInt("width"),
            height = result.optInt("height"),
            psnrDb = if (result.isNull("psnr_db")) null else result.optDouble("psnr_db"),
            ssim = result.optDouble("ssim", 0.0),
            meanAbsDiff = result.optDouble("mean_abs_diff", 0.0),
            identical = result.optBoolean("identical", false),
            comparedPixels = result.optLong("compared_pixels", 0L),
            error = null,
        )
    } catch (e: Exception) {
        MetricsResult(error = errorMessage(e))
    }

    /** Метрики для content/file URI: копирует входы в cache, считает Rust compare_metrics, чистит temp. */
    fun compareMetricsForUris(
        context: Context,
        inputUri: Uri,
        outputUri: Uri,
        kind: String,
        width: Int? = null,
        height: Int? = null,
    ): MetricsResult {
        val dir = File(context.cacheDir, "compare-${System.nanoTime()}").apply { mkdirs() }
        val a = File(dir, "a.bin")
        val b = File(dir, "b.bin")
        return try {
            val inA = context.contentResolver.openInputStream(inputUri)
                ?: return MetricsResult(error = AppText.str(R.string.l10n_0045, inputUri))
            inA.use { input -> a.outputStream().use { output -> input.copyTo(output) } }
            val inB = context.contentResolver.openInputStream(outputUri)
                ?: return MetricsResult(error = AppText.str(R.string.l10n_0046, outputUri))
            inB.use { input -> b.outputStream().use { output -> input.copyTo(output) } }
            compareMetrics(
                inputA = a.absolutePath,
                inputB = b.absolutePath,
                kind = kind,
                ffmpegPath = Engine.ffmpeg(context).absolutePath,
                width = width,
                height = height,
            )
        } catch (e: Exception) {
            MetricsResult(error = errorMessage(e))
        } finally {
            dir.deleteRecursively()
        }
    }

    fun querySelectionStats(queryJson: String): SelectionResult = try {
        val result = JSONObject(ffiQuerySelection(queryJson))
        val ids = mutableListOf<Long>()
        result.optJSONArray("items")?.let { array ->
            for (i in 0 until array.length()) {
                val raw = array.optJSONObject(i)?.optString("id") ?: continue
                raw.toLongOrNull()?.let { ids += it }
            }
        }
        val stats = result.optJSONObject("stats")
        SelectionResult(
            ids = ids,
            stats = SelectionStats(
                count = stats?.optInt("count") ?: ids.size,
                photos = stats?.optInt("photos") ?: 0,
                videos = stats?.optInt("videos") ?: 0,
                totalBytes = stats?.optLong("total_bytes") ?: 0L,
            ),
            error = null,
        )
    } catch (e: Exception) {
        SelectionResult(emptyList(), SelectionStats(), errorMessage(e))
    }

    private fun parseProbeResult(mediaId: Long, raw: String): ProbeResult = try {
        val result = JSONObject(raw)
        val list = mutableListOf<String>()
        result.optJSONArray("features")?.let { array ->
            for (i in 0 until array.length()) list += array.getString(i)
        }
        val probe = result.optJSONObject("probe")
        ProbeResult(mediaId, list, probe?.optString("format")?.takeIf { it.isNotEmpty() }, null)
    } catch (e: Exception) {
        ProbeResult(mediaId, emptyList(), null, errorMessage(e))
    }

    private fun copyToProbeCache(context: Context, entry: MediaEntry): File? {
        val dir = File(context.cacheDir, "probe").apply { mkdirs() }
        val ext = entry.format.ifEmpty { entry.extension.ifEmpty { if (entry.kind == MediaKind.PHOTO) "img" else "mp4" } }
        val file = File(dir, "probe_${entry.id}_${System.nanoTime()}.$ext")
        return try {
            context.contentResolver.openInputStream(entry.uri)?.use { input ->
                file.outputStream().use { output -> input.copyTo(output) }
                file
            } ?: run {
                file.delete()
                null
            }
        } catch (_: Exception) {
            file.delete()
            null
        }
    }

    private fun probeByPath(context: Context, entry: MediaEntry, file: File): ProbeResult {
        val request = JSONObject()
            .put("media_id", entry.id.toString())
            .put("kind", mediaKind(entry))
            .put("path", file.absolutePath)
            .put("format_hint", entry.format.ifEmpty { entry.extension })
        if (entry.kind == MediaKind.VIDEO) {
            request.put("ffmpeg_path", Engine.ffmpeg(context).absolutePath)
        }
        return parseProbeResult(entry.id, ffiProbeFeatures(request.toString()))
    }

    /**
     * Probe дополнений через Rust `probe_features`: фото — через `ParcelFileDescriptor`
     * (fallback копирование в cache при ошибке), видео — временная копия для ffprobe.
     * Ошибка возвращается как typed-строка, а не пустой список.
     */
    fun probeFeaturesForEntry(context: Context, entry: MediaEntry): ProbeResult {
        if (entry.kind == MediaKind.PHOTO) {
            try {
                val pfd = context.contentResolver.openFileDescriptor(entry.uri, "r")
                if (pfd != null) {
                    pfd.use { descriptor ->
                        val request = JSONObject()
                            .put("media_id", entry.id.toString())
                            .put("kind", "photo")
                            .put("fd", descriptor.fd)
                            .put("format_hint", entry.format.ifEmpty { entry.name.substringAfterLast('.', "") })
                        return parseProbeResult(entry.id, ffiProbeFeatures(request.toString()))
                    }
                }
            } catch (_: Exception) {
                // Ниже — fallback через копию файла в cache (например, потоковый fd).
            }
        }
        val temp = copyToProbeCache(context, entry)
            ?: return ProbeResult(entry.id, emptyList(), null, AppText.str(R.string.l10n_0047, entry.name))
        return try {
            probeByPath(context, entry, temp)
        } catch (e: Exception) {
            ProbeResult(entry.id, emptyList(), null, errorMessage(e))
        } finally {
            temp.delete()
        }
    }
    private inline fun controlCall(block: () -> String): JobControlResult = try {
        JobControlResult(true, JSONObject(block()), null)
    } catch (e: Exception) {
        JobControlResult(false, null, errorMessage(e))
    }

    fun startConversionJob(
        jobId: String,
        entries: List<MediaEntry>,
        inputFiles: Map<Long, File>,
        layoutRows: List<LayoutRow>,
        outputRoot: File,
        ffmpegPath: String,
        plan: ConversionPlan,
        cores: Int,
        availRam: Long?,
        tempTenths: Int?,
        maxPixels: Long,
    ): StartedJob {
        return try {
            val layoutByMedia = layoutRows.associateBy { it.mediaId }
            val profile = resolveSoc().profile
            val photosCount = entries.count { it.kind == MediaKind.PHOTO }
            val flowInput = photoFlowInputJson(
                plan.settings, cores, availRam, tempTenths, photosCount, maxPixels, profile, false,
            )
            val items = JSONArray()
            for (entry in entries) {
                val row = layoutByMedia[entry.id.toString()]
                    ?: return StartedJob(jobId, 0, AppText.str(R.string.l10n_0048, entry.name))
                val input = inputFiles[entry.id]
                    ?: return StartedJob(jobId, 0, AppText.str(R.string.l10n_0049, entry.name))
                items.put(
                    JSONObject()
                        .put("media", mediaItem(entry))
                        .put("relative_output_path", row.relativePath)
                        .put("input_path", input.absolutePath),
                )
            }
            val runPolicy = JSONObject()
                .put("max_concurrency", 8)
                .put("charging_only", false)
                .put("min_battery_percent", 0)
                .put("max_fgs_minutes", 360)
                .put("power_mode", powerModeKey(plan.settings.powerMode))
                .put("smart_photo_parallelism", plan.settings.smartPhoto)
            val request = JSONObject()
                .put("job_id", jobId)
                .put("created_at_ms", System.currentTimeMillis())
                .put("output_root", outputRoot.absolutePath)
                .put("ffmpeg_path", ffmpegPath)
                .put("items", items)
                .put("photo_settings", photoSettingsJson(plan.photo, plan.featurePolicies))
                .put("video_settings", videoSettingsJson(plan.video, plan.featurePolicies))
                .put("run_policy", runPolicy)
                .put("thermal_policy", thermalPolicyJson(plan.settings.thermal))
                .put("photo_flow_input", flowInput)
                .put("soc_info", socInfoJson(SocInfoReader.read()))
            val started = JSONObject(ffiStartJob(request.toString()))
            val flowWorkers = started.optJSONObject("flow_decision")?.optInt("workers") ?: 0
            StartedJob(started.optString("job_id", jobId), flowWorkers, null)
        } catch (e: Exception) {
            StartedJob(jobId, 0, errorMessage(e))
        }
    }

    fun pauseJob(jobId: String): JobControlResult = controlCall { ffiPauseJob(jobId) }
    fun resumeJob(jobId: String): JobControlResult = controlCall { ffiResumeJob(jobId) }
    fun cancelJob(jobId: String): JobControlResult = controlCall { ffiCancelJob(jobId) }
    fun jobSnapshot(jobId: String): JobControlResult = controlCall { ffiJobSnapshot(jobId) }
    fun updatePowerMode(mode: Int): Boolean = try {
        ffiSetPowerMode(mode.toUByte())
        true
    } catch (_: Exception) {
        false
    }

    fun setProgressListener(listener: ProgressListener): Boolean = try {
        ffiSetProgressListener(listener)
        true
    } catch (_: Exception) {
        false
    }

    fun clearProgressListener() {
        try {
            ffiClearProgressListener()
        } catch (_: Exception) {
        }
    }

    data class IndexStats(val indexed: Int, val total: Int, val error: String?)

    fun ingestMedia(entries: List<MediaEntry>, features: Map<Long, List<String>> = emptyMap()): IndexStats = try {
        val result = JSONObject(ffiIngestMedia(itemsArray(entries, features).toString()))
        IndexStats(result.optInt("indexed"), result.optInt("total"), null)
    } catch (e: Exception) {
        IndexStats(0, 0, errorMessage(e))
    }

    fun clearMediaIndex(): Boolean = try {
        ffiClearIndex()
        true
    } catch (_: Exception) {
        false
    }

    fun querySelection(queryJson: String): JobControlResult = controlCall { ffiQuerySelection(queryJson) }

    fun indexStats(): JSONObject? = try {
        JSONObject(ffiIndexStats())
    } catch (_: Exception) {
        null
    }

}
