package dev.randoteam.shrink.data.jobs

import dev.randoteam.shrink.MediaEntry
import androidx.annotation.StringRes
import dev.randoteam.shrink.R
import org.json.JSONArray
import org.json.JSONObject

data class HistoryItem(
    val id: Long,
    val name: String,
    val kind: String, // photo | video
    val uri: String,
    val folder: String,
    val bucket: String,
    val dateMs: Long,
    val sizeBytes: Long,
    val width: Int,
    val height: Int,
    val durationMs: Long,
    val mime: String,
    val format: String,
    val state: String,
    val error: String?,
    val outputUri: String?,
    val outputBytes: Long,
) {
    fun toEntry(): MediaEntry = MediaEntry(
        id = id,
        uri = android.net.Uri.parse(uri),
        kind = if (kind == "video") dev.randoteam.shrink.MediaKind.VIDEO else dev.randoteam.shrink.MediaKind.PHOTO,
        name = name,
        folder = folder,
        bucket = bucket,
        dateMs = dateMs,
        sizeBytes = sizeBytes,
        width = width,
        height = height,
        durationMs = durationMs,
        mime = mime,
        format = format,
    )
}

object HistoryJson {
    fun itemsToJson(items: List<HistoryItem>): String {
        val array = JSONArray()
        items.forEach { item ->
            array.put(
                JSONObject()
                    .put("id", item.id)
                    .put("name", item.name)
                    .put("kind", item.kind)
                    .put("uri", item.uri)
                    .put("folder", item.folder)
                    .put("bucket", item.bucket)
                    .put("dateMs", item.dateMs)
                    .put("sizeBytes", item.sizeBytes)
                    .put("width", item.width)
                    .put("height", item.height)
                    .put("durationMs", item.durationMs)
                    .put("mime", item.mime)
                    .put("format", item.format)
                    .put("state", item.state)
                    .put("error", item.error ?: JSONObject.NULL)
                    .put("outputUri", item.outputUri ?: JSONObject.NULL)
                    .put("outputBytes", item.outputBytes),
            )
        }
        return array.toString()
    }

    fun itemsFromJson(raw: String): List<HistoryItem> = try {
        val array = JSONArray(raw)
        (0 until array.length()).mapNotNull { i ->
            val o = array.optJSONObject(i) ?: return@mapNotNull null
            HistoryItem(
                id = o.optLong("id"),
                name = o.optString("name"),
                kind = o.optString("kind", "photo"),
                uri = o.optString("uri"),
                folder = o.optString("folder"),
                bucket = o.optString("bucket"),
                dateMs = o.optLong("dateMs"),
                sizeBytes = o.optLong("sizeBytes"),
                width = o.optInt("width"),
                height = o.optInt("height"),
                durationMs = o.optLong("durationMs"),
                mime = o.optString("mime"),
                format = o.optString("format"),
                state = o.optString("state", "pending"),
                error = if (o.isNull("error")) null else o.optString("error").takeIf { it.isNotEmpty() },
                outputUri = if (o.isNull("outputUri")) null else o.optString("outputUri").takeIf { it.isNotEmpty() },
                outputBytes = o.optLong("outputBytes"),
            )
        }
    } catch (_: Exception) {
        emptyList()
    }
}

enum class HistoryFilter(@StringRes val titleRes: Int, val status: String?) {
    ALL(R.string.history_all, null),
    COMPLETED(R.string.history_completed, "completed"),
    PARTIAL(R.string.history_partial, "partially_completed"),
    CANCELLED(R.string.history_cancelled, "cancelled"),
    INTERRUPTED(R.string.history_interrupted, "interrupted"),
    FAILED(R.string.history_failed, "failed"),
    ;

    val title: String get() = dev.randoteam.shrink.AppText.str(titleRes)
}

data class HistoryRecord(
    val jobId: String,
    val createdAtMs: Long,
    val finishedAtMs: Long?,
    val status: String,
    val totalItems: Int,
    val photos: Int,
    val videos: Int,
    val succeeded: Int,
    val failed: Int,
    val cancelled: Int,
    val beforeBytes: Long,
    val savedBytes: Long,
    val predictedLowBytes: Long?,
    val predictedExpectedBytes: Long?,
    val predictedHighBytes: Long?,
    val photoCodec: String,
    val videoContainer: String,
    val pauseReason: String?,
    val message: String?,
    val items: List<HistoryItem>,
) {
    val retryableEntries: List<MediaEntry>
        get() = items.filter { it.state == "failed" || it.state == "interrupted" || it.state == "cancelled" }.map { it.toEntry() }
}
