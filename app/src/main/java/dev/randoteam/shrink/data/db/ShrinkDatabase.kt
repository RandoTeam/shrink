package dev.randoteam.shrink.data.db

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

@Database(entities = [MediaFeatureEntity::class, JobHistoryEntity::class, JobQueueEntity::class], version = 3, exportSchema = false)
abstract class ShrinkDatabase : RoomDatabase() {
    abstract fun mediaFeatureDao(): MediaFeatureDao
    abstract fun jobHistoryDao(): JobHistoryDao
    abstract fun jobQueueDao(): JobQueueDao

    companion object {
        fun build(context: Context): ShrinkDatabase =
            Room.databaseBuilder(context.applicationContext, ShrinkDatabase::class.java, "shrink.db")
                .fallbackToDestructiveMigration()
                // Небольшая локальная БД (история/кэш/очередь); сервис обращается к очереди
                // синхронно из onStartCommand/onTimeout, поэтому main-thread запросы разрешены.
                .allowMainThreadQueries()
                .build()
    }
}
