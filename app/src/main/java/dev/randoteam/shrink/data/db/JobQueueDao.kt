package dev.randoteam.shrink.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.Query

@Dao
interface JobQueueDao {
    @Insert
    fun insert(entity: JobQueueEntity): Long

    @Query("SELECT * FROM job_queue ORDER BY id ASC")
    fun all(): List<JobQueueEntity>

    @Query("SELECT * FROM job_queue ORDER BY id ASC LIMIT 1")
    fun first(): JobQueueEntity?

    @Query("DELETE FROM job_queue WHERE id = :id")
    fun delete(id: Long)

    @Query("DELETE FROM job_queue")
    fun clear()

    @Query("SELECT COUNT(*) FROM job_queue")
    fun count(): Int
}
