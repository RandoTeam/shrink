package dev.randoteam.shrink

import android.net.Uri
import androidx.annotation.StringRes

enum class MediaKind { PHOTO, VIDEO }

data class MediaEntry(
    val id: Long,
    val uri: Uri,
    val kind: MediaKind,
    val name: String,
    val folder: String,
    val bucket: String,
    val dateMs: Long,
    val sizeBytes: Long,
    val width: Int,
    val height: Int,
    val durationMs: Long,
    val mime: String,
    val format: String,
    val companionUris: List<String> = emptyList(),
) {
    val extension: String
        get() = name.substringAfterLast('.', "").lowercase().ifEmpty { format.lowercase() }
}

enum class FeaturePolicy(val key: String) { PRESERVE("preserve"), REMOVE("remove") }

enum class PhotoCodec(val ext: String, val mime: String, val title: String) {
    JXL("jxl", "image/jxl", "JPEG XL"),
    AVIF("avif", "image/avif", "AVIF"),
    WEBP("webp", "image/webp", "WebP"),
    JPEG("jpg", "image/jpeg", "JPEG"),
    PNG("png", "image/png", "PNG"),
    GIF("gif", "image/gif", "GIF"),
    BMP("bmp", "image/bmp", "BMP"),
    TIFF("tiff", "image/tiff", "TIFF"),
}

data class PhotoConfig(
    val codec: PhotoCodec = PhotoCodec.JXL,
    val lossless: Boolean = false,
    val quality: Int = 90,
    val effort: Int = 7,
    val resizeW: String = "",
    val resizeH: String = "",
    val stripMetadata: Boolean = false,
)

enum class VideoEncoder(val title: String) { SVT_AV1("SVT-AV1"), AOM_AV1("libaom AV1") }

enum class VideoContainer(val ext: String, val mime: String, val title: String) {
    MP4("mp4", "video/mp4", "MP4"),
    MKV("mkv", "video/x-matroska", "MKV"),
    WEBM("webm", "video/webm", "WebM"),
}

enum class AudioCodec(@StringRes val titleRes: Int) {
    COPY(R.string.audio_copy),
    OPUS(R.string.audio_opus),
    AAC(R.string.audio_aac),
    ;

    val title: String get() = AppText.str(titleRes)
}

data class VideoConfig(
    val encoder: VideoEncoder = VideoEncoder.SVT_AV1,
    val container: VideoContainer = VideoContainer.MP4,
    val crf: Int = 28,
    val useBitrate: Boolean = false,
    val bitrateKbps: Int = 1500,
    val preset: Int = 6,
    val tenBit: Boolean = true,
    val filmGrain: Int = 8,
    val filmGrainDenoise: Boolean = false,
    val denoise: Int = 1,
    val sharpen: Int = 1,
    val deband: Boolean = true,
    val resizeW: String = "",
    val resizeH: String = "",
    val audio: AudioCodec = AudioCodec.COPY,
    val audioKbps: Int = 128,
)

data class ThermalConfig(
    val enabled: Boolean = false,
    val stopC: Int = 45,
    val resumeOverride: Boolean = false,
    val resumeC: Int = 42,
)

enum class SocProfile { GENERIC, SNAPDRAGON_8_GEN_3, SNAPDRAGON_8_ELITE }

enum class OutputLayoutMode(val key: String, @StringRes val titleRes: Int) {
    MIRROR("mirror", R.string.layout_mirror),
    FLAT("flat", R.string.layout_flat),
    BY_TYPE("by_type", R.string.layout_by_type),
    CUSTOM("custom", R.string.layout_custom),
    ;

    val title: String get() = AppText.str(titleRes)
}

enum class LayoutRuleMatch(val key: String, @StringRes val titleRes: Int) {
    FILE("file", R.string.rule_file),
    FOLDER("folder", R.string.rule_folder),
    MEDIA_TYPE("media_type", R.string.rule_media_type),
    ;

    val title: String get() = AppText.str(titleRes)
}

data class LayoutRuleConfig(
    val match: LayoutRuleMatch,
    val key: String,
    val subfolder: String,
)

data class SelectionStats(
    val count: Int = 0,
    val photos: Int = 0,
    val videos: Int = 0,
    val totalBytes: Long = 0L,
)

data class AppSettings(
    val powerMode: Int = 3,
    val smartPhoto: Boolean = true,
    val thermal: ThermalConfig = ThermalConfig(),
    val darkTheme: Boolean? = null, // null = system
    val dynamicColor: Boolean = true,
    val chargingOnly: Boolean = false,
    val onboardingDone: Boolean = false,
    val outputMode: String = "mediastore", // mediastore | saf
    val safTreeUri: String? = null,
    val layoutMode: OutputLayoutMode = OutputLayoutMode.MIRROR,
    val layoutPhotoSubfolder: String = "Photos",
    val layoutVideoSubfolder: String = "Videos",
    val layoutRules: List<LayoutRuleConfig> = emptyList(),
    val defaultPhotoPolicy: FeaturePolicy = FeaturePolicy.PRESERVE,
) {
    val powerTitle: String get() = AppText.str(powerModeTitleRes(powerMode))
}

@StringRes
fun powerModeTitleRes(mode: Int): Int = when (mode) {
    1 -> R.string.power_economy
    2 -> R.string.power_light
    3 -> R.string.power_balanced
    4 -> R.string.power_fast
    5 -> R.string.power_maximum
    else -> R.string.power_balanced
}

/** DTO решения о параллелизме фото из Rust `PhotoFlowDecision` (шаг 25.1). */
data class FlowDecision(
    val workers: Int,
    val threadsPerWorker: Int,
    val cpuLimit: Int,
    val ramLimit: Int,
    val tempLimit: Int,
    val socLimit: Int,
    val queueLimit: Int,
    val limiting: String,
    val reason: String,
)

fun formatBytes(bytes: Long): String {
    val units = listOf(
        R.string.unit_b,
        R.string.unit_kib,
        R.string.unit_mib,
        R.string.unit_gib,
        R.string.unit_tib,
    )
    var value = bytes.toDouble()
    var u = 0
    while (value >= 1024.0 && u < units.lastIndex) {
        value /= 1024.0
        u++
    }
    val unit = AppText.str(units[u])
    return if (u == 0) "$bytes $unit" else String.format(java.util.Locale.ROOT, "%.1f %s", value, unit)
}
