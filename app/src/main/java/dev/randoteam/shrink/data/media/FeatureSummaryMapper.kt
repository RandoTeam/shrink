package dev.randoteam.shrink.data.media

import androidx.annotation.StringRes
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.CoreBridge
import dev.randoteam.shrink.R

/** Преобразование Rust FeaturePlan в локализованную строку «N из M» и флаг блокировки (шаг 29/36). */
object FeatureSummaryMapper {
    @StringRes
    fun featureTitleRes(feature: String): Int? = when (feature) {
        "motion_photo" -> R.string.feature_name_motion_photo
        "ultra_hdr_gainmap" -> R.string.feature_name_ultra_hdr_gainmap
        "hdr_gainmap_proxdr" -> R.string.feature_name_hdr_gainmap_proxdr
        "icc_profile" -> R.string.feature_name_icc_profile
        "exif_xmp" -> R.string.feature_name_exif_xmp
        "gps_location" -> R.string.feature_name_gps_location
        "animated_image" -> R.string.feature_name_animated_image
        "alpha_channel" -> R.string.feature_name_alpha_channel
        "hdr10" -> R.string.feature_name_hdr10
        "hlg" -> R.string.feature_name_hlg
        "hdr10_plus" -> R.string.feature_name_hdr10_plus
        "dolby_vision" -> R.string.feature_name_dolby_vision
        "color_tags_mastering" -> R.string.feature_name_color_tags_mastering
        "spherical_360" -> R.string.feature_name_spherical_360
        "spatial_audio" -> R.string.feature_name_spatial_audio
        "multi_audio_tracks" -> R.string.feature_name_multi_audio_tracks
        "subtitles" -> R.string.feature_name_subtitles
        "chapters" -> R.string.feature_name_chapters
        "cover_art" -> R.string.feature_name_cover_art
        else -> null
    }

    fun localizedTitle(entry: CoreBridge.FeaturePlanEntry): String =
        featureTitleRes(entry.feature)?.let(AppText::str) ?: entry.title

    fun localizedTitle(feature: String, fallback: String): String =
        featureTitleRes(feature)?.let(AppText::str) ?: fallback

    fun counterText(entry: CoreBridge.FeaturePlanEntry): String =
        AppText.str(R.string.feature_counter, localizedTitle(entry), entry.present, entry.total)

    fun blocked(plan: CoreBridge.FeaturePlanView): Boolean =
        !plan.allowed || plan.entries.any { it.available && it.outcome == "blocked" }
}
