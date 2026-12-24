package dev.randoteam.shrink.ui.compare

import dev.randoteam.shrink.MediaEntry

data class CompareRequest(
    val entry: MediaEntry,
    val outputUri: String,
    val outputBytes: Long,
    val outputFormat: String,
    val outputMime: String,
)
