package dev.randoteam.shrink.data.jobs

import android.content.Context
import java.io.File

/** Очистка staging-файлов и каталогов заданий после прерывания (шаги 33/39). */
object StagingCleanup {
    data class Report(val removedJobs: Int, val removedParts: Int)

    fun cleanStaging(context: Context): Report {
        var removedJobs = 0
        var removedParts = 0
        fun scan(dir: File) {
            if (!dir.isDirectory) return
            dir.listFiles()?.forEach { file ->
                if (file.isDirectory) {
                    scan(file)
                } else if (file.name.startsWith(".shrink-part") || file.name.contains(".shrink-part-")) {
                    if (file.delete()) removedParts++
                }
            }
        }
        scan(context.cacheDir)
        val jobsDir = File(context.cacheDir, "jobs")
        if (jobsDir.isDirectory) {
            jobsDir.listFiles()?.forEach { child ->
                if (child.isDirectory && deleteRecursively(child)) removedJobs++
            }
        }
        return Report(removedJobs, removedParts)
    }

    private fun deleteRecursively(file: File): Boolean {
        if (file.isDirectory) {
            file.listFiles()?.forEach { deleteRecursively(it) }
        }
        return file.delete()
    }
}
