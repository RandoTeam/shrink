package dev.randoteam.shrink.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query

@Dao
interface MediaFeatureDao {
    @Query("SELECT * FROM media_features WHERE mediaId = :mediaId LIMIT 1")
    fun find(mediaId: Long): MediaFeatureEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    fun upsert(entity: MediaFeatureEntity)

    @Query("DELETE FROM media_features WHERE mediaId = :mediaId")
    fun delete(mediaId: Long)

    @Query("DELETE FROM media_features")
    fun clear()

    @Query("SELECT COUNT(*) FROM media_features")
    fun count(): Int
}
