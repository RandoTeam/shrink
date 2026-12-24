package dev.randoteam.shrink.data.soc

import java.io.File
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Чтение sysfs-топологии CPU (шаг 38): частоты, capacity, online-ядра с fallback. */
object SocInfoReader {
    data class Observations(
        val maxFreqKhz: List<Int>,
        val capacities: List<Int>,
        val onlineCores: List<Int>?,
        val notes: List<String>,
    ) {
        val onlineCount: Int? get() = onlineCores?.size
    }

    private val cpuDir = Regex("cpu(\\d+)")

    fun read(root: File = File("/sys/devices/system/cpu")): Observations {
        val notes = mutableListOf<String>()
        val frequencies = mutableListOf<Int>()
        val capacities = mutableListOf<Int>()
        val cpuIndices = try {
            root.listFiles()?.mapNotNull { cpuDir.matchEntire(it.name)?.groupValues?.get(1)?.toIntOrNull() }
                ?.sorted() ?: emptyList()
        } catch (_: Exception) {
            emptyList()
        }
        if (cpuIndices.isEmpty()) {
            notes += AppText.str(R.string.l10n_0098, root.path)
        }
        for (idx in cpuIndices) {
            val maxFreq = readInt(File(root, "cpu$idx/cpufreq/cpuinfo_max_freq"))
            if (maxFreq != null && maxFreq > 0) frequencies += maxFreq
            val capacity = readInt(File(root, "cpu$idx/cpu_capacity"))
                ?: readInt(File(root, "cpu$idx/topology/cpu_capacity"))
            if (capacity != null && capacity > 0) capacities += capacity
        }
        if (cpuIndices.isNotEmpty() && frequencies.isEmpty()) notes += AppText.str(R.string.l10n_0099)
        if (cpuIndices.isNotEmpty() && capacities.isEmpty()) notes += AppText.str(R.string.l10n_0100)
        val online = parseOnline(readText(File(root, "online")))
        if (online != null) {
            notes += AppText.str(R.string.l10n_0101, online.size, cpuIndices.size.coerceAtLeast(online.size))
        } else if (cpuIndices.isNotEmpty()) {
            notes += AppText.str(R.string.l10n_0102, cpuIndices.size)
        }
        return Observations(frequencies, capacities, online, notes)
    }

    private fun readText(file: File): String? = try {
        if (file.isFile && file.canRead()) file.readText().trim() else null
    } catch (_: Exception) {
        null
    }

    private fun readInt(file: File): Int? = readText(file)?.toIntOrNull()

    /** Парсит cpulist вида `0-3,5,7-8`; при ошибке возвращает null. */
    fun parseOnline(raw: String?): List<Int>? {
        val text = raw?.trim().orEmpty()
        if (text.isEmpty()) return null
        val result = sortedSetOf<Int>()
        for (part in text.split(',')) {
            val token = part.trim()
            if (token.isEmpty()) return null
            if ('-' in token) {
                val pieces = token.split('-')
                if (pieces.size != 2) return null
                val from = pieces[0].toIntOrNull() ?: return null
                val to = pieces[1].toIntOrNull() ?: return null
                if (from < 0 || to < from || to - from > 1024) return null
                for (i in from..to) result += i
            } else {
                val value = token.toIntOrNull() ?: return null
                if (value < 0) return null
                result += value
            }
        }
        return result.toList()
    }
}
