package dev.randoteam.shrink.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query

@Dao
interface JobHistoryDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    fun upsert(entity: JobHistoryEntity)

    @Query("SELECT * FROM job_history ORDER BY createdAtMs DESC")
    fun all(): List<JobHistoryEntity>

    @Query("SELECT * FROM job_history WHERE status = :status ORDER BY createdAtMs DESC")
    fun byStatus(status: String): List<JobHistoryEntity>

    @Query("SELECT * FROM job_history WHERE jobId = :jobId LIMIT 1")
    fun find(jobId: String): JobHistoryEntity?

    @Query("UPDATE job_history SET status = :status, finishedAtMs = :finishedAtMs, message = :message WHERE jobId = :jobId")
    fun markStatus(jobId: String, status: String, finishedAtMs: Long, message: String?)

    @Query("DELETE FROM job_history WHERE jobId = :jobId")
    fun delete(jobId: String)

    @Query("DELETE FROM job_history")
    fun clear()

    @Query("SELECT COUNT(*) FROM job_history")
    fun count(): Int
}
