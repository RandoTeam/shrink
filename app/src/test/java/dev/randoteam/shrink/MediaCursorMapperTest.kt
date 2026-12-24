package dev.randoteam.shrink

import android.database.MatrixCursor
import android.provider.MediaStore
import dev.randoteam.shrink.data.media.MediaCursorMapper
import dev.randoteam.shrink.data.media.MediaStoreRepository
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class MediaCursorMapperTest {
    @Test
    fun mapsImageCursorColumnsAndFallsBackToDateAdded() {
        val cursor = MatrixCursor(MediaStoreRepository.imageProjection)
        cursor.addRow(arrayOf<Any?>(11L, "photo.jpg", "Pictures/1/", 0L, 1000L, 2048L, 640, 480, "image/jpeg"))
        cursor.addRow(arrayOf<Any?>(12L, "scan.png", "Pictures/1", 1_700_000_000_000L, 500L, 512L, 10, 20, "image/png"))

        val out = MediaCursorMapper.mapImages(cursor, MediaStore.Images.Media.EXTERNAL_CONTENT_URI)
        assertEquals(2, out.size)
        val first = out[0]
        assertEquals(11L, first.id)
        assertEquals(MediaKind.PHOTO, first.kind)
        assertEquals("photo.jpg", first.name)
        assertEquals("Pictures/1", first.folder)
        assertEquals("1", first.bucket)
        assertEquals(1_000_000L, first.dateMs)
        assertEquals(2048L, first.sizeBytes)
        assertEquals(640, first.width)
        assertEquals(480, first.height)
        assertEquals("image/jpeg", first.mime)
        assertEquals("jpg", first.format)
        assertEquals("jpg", first.extension)
        assertTrue(first.uri.toString().endsWith("/11"))
        val second = out[1]
        assertEquals(1_700_000_000_000L, second.dateMs)
        assertEquals("png", second.format)
    }

    @Test
    fun mapsVideoCursorColumnsIncludingDuration() {
        val cursor = MatrixCursor(MediaStoreRepository.videoProjection)
        cursor.addRow(arrayOf<Any?>(21L, "clip.mp4", "Movies/2/", 0L, 2000L, 4096L, 320, 240, "video/mp4", 12345L))
        val out = MediaCursorMapper.mapVideos(cursor, MediaStore.Video.Media.EXTERNAL_CONTENT_URI)
        assertEquals(1, out.size)
        val video = out[0]
        assertEquals(MediaKind.VIDEO, video.kind)
        assertEquals("Movies/2", video.folder)
        assertEquals("2", video.bucket)
        assertEquals(12_345L, video.durationMs)
        assertEquals(320, video.width)
        assertEquals("mp4", video.format)
    }

    @Test
    fun missingOptionalColumnsUseDefaults() {
        val cursor = MatrixCursor(arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME))
        cursor.addRow(arrayOf<Any?>(31L, "bare.jpg"))
        val out = MediaCursorMapper.mapImages(cursor, MediaStore.Images.Media.EXTERNAL_CONTENT_URI)
        assertEquals(1, out.size)
        assertEquals(0L, out[0].sizeBytes)
        assertEquals("image/*", out[0].mime)
        assertEquals("", out[0].bucket)
    }
}
