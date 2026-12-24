package dev.randoteam.shrink

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.randoteam.shrink.core.FfiException
import dev.randoteam.shrink.core.ProgressListener
import dev.randoteam.shrink.core.cancelJob
import dev.randoteam.shrink.core.clearIndex
import dev.randoteam.shrink.core.clearProgressListener
import dev.randoteam.shrink.core.computePhotoFlow
import dev.randoteam.shrink.core.coreVersion
import dev.randoteam.shrink.core.detectSocProfile
import dev.randoteam.shrink.core.estimatePhoto
import dev.randoteam.shrink.core.featureSummary
import dev.randoteam.shrink.core.ffiSchemaVersion
import dev.randoteam.shrink.core.indexStats
import dev.randoteam.shrink.core.ingestMedia
import dev.randoteam.shrink.core.jobManifest
import dev.randoteam.shrink.core.jobSnapshot
import dev.randoteam.shrink.core.listJobs
import dev.randoteam.shrink.core.nativeImageDecodeToPam
import dev.randoteam.shrink.core.nativeImageLibsVersions
import dev.randoteam.shrink.core.nativeImageProbe
import dev.randoteam.shrink.core.pauseJob
import dev.randoteam.shrink.core.planLayout
import dev.randoteam.shrink.core.powerThreads
import dev.randoteam.shrink.core.powerThreadsTable
import dev.randoteam.shrink.core.preflight
import dev.randoteam.shrink.core.probeFeatures
import dev.randoteam.shrink.core.querySelection
import dev.randoteam.shrink.core.resolvePhotoFeatures
import dev.randoteam.shrink.core.resolveSocProfile
import dev.randoteam.shrink.core.resolveVideoFeatures
import dev.randoteam.shrink.core.resumeJob
import dev.randoteam.shrink.core.setPowerMode
import dev.randoteam.shrink.core.setProgressListener
import dev.randoteam.shrink.core.startJob
import dev.randoteam.shrink.core.thermalEvent
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.CopyOnWriteArrayList

// Мини-фикстура AVIF 64x48 (libaom), сгенерирована host-ffmpeg для smoke probe/decode.
private const val SMOKE_AVIF_BASE64 = "AAAAIGZ0eXBhdmlmAAAAAGF2aWZtaWYxbWlhZk1BMUIAAAD5bWV0YQAAAAAAAAAvaGRscgAAAAAAAAAAcGljdAAAAAAAAAAAAAAAAFBpY3R1cmVIYW5kbGVyAAAAAA5waXRtAAAAAAABAAAAHmlsb2MAAAAARAAAAQABAAAAAQAAASEAAAJdAAAAKGlpbmYAAAAAAAEAAAAaaW5mZQIAAAAAAQAAYXYwMUNvbG9yAAAAAGppcHJwAAAAS2lwY28AAAAUaXNwZQAAAAAAAABAAAAAMAAAABBwaXhpAAAAAAMICAgAAAAMYXYxQ4EADAAAAAATY29scm5jbHgAAgACAAIAAAAAF2lwbWEAAAAAAAAAAQABBAECgwQAAAJlbWRhdAoKAAAAAq/3m18gCDLOBBAAvABJJggkuujdSsn3uNoKL0HzJfOP+wja/CTA+2gHIUr3+zaZ80cuIICQmuI6w0yVWDQtSHWAxByzeRksGt6erq4dGark/XRZCjjsFVQZyus+WWkBlZhRurmdfvexOAPzNV7pdh89BWlPm5Ex8EpmtAUxxAtP+wLJcRSRA9MA+pCl5BrAm+VBG02olJlyBCcvPRWtk9sLoWNE6gwDfNeziJCXKamtSwJ2QIXaQOa9ORr81Rwd2kUeF3Xlywhv+BXKebh8wsJ7ZKEIAIXqkD1Vt/u3VCG+yEKn/3fBflCvMOOJzZFyYmMVCUC5vlSKBciStswhOh26bM7xKsmbmCKYvbXIB9lhO1HRA/HjqAMqcpKb2N3lgK0ntVJLq8ocHbnFJO/0R84QXmg90jW7RtPSzlwe6Sn1vrOxZDDiptm1I5L17EaZS0UJJY36q9tETk7ffa87zDJ8S8XspPN7yxoOtzCAY4dOcfeSRJVzTZ0rMjPbICbg4EZKUikQmAweeS5TL8Hx1bAhjDUDxtQioT3XRROQAURVvnnGfVexjp05QMC/jOVbrZLHJlR/st5mY1pgj9Y052Xj1Sd4aFaY823JaTkPiz0qb+sOVvYFen5YzSVZm+JqWhcfRu6OfRC8ZOEouj8kIHRZFHA7Pe43rUT1GZGJ2HcDI+7TTipGw3qIqVJ7TWTNRLv8tEO3DAj4y1C+NRZ+Fn4FYumXpErb4N9EuIimjDZI74H7bD+sATcSCIugSoEjZvDMLdUTnPt2d3f2MOcH6AY2SuJ9ytSO"
// Мини-фикстуры для Android-проверки реального Rust-раннера (start_job):
// PNG 32x24 и MP4 32x24 (H.264/AAC, 0.6 c), сгенерированы host-ffmpeg.
private const val RUNNER_PHOTO_PNG_BASE64 = "iVBORw0KGgoAAAANSUhEUgAAACAAAAAYCAIAAAAUMWhjAAAACXBIWXMAAAABAAAAAQBPJcTWAAAAJElEQVR4nGP8y0BbwEJj80ctGLVg1IJRC0YtGLVg1IJRC6gEALDRAVsFx9j5AAAAAElFTkSuQmCC"
private const val RUNNER_VIDEO_MP4_BASE64 = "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"


/**
 * Дымовой контрактный тест UniFFI-моста Rust-ядра на эмуляторе/устройстве (шаг 25 плана):
 * реальная загрузка libshrink_ffi.so + libjnidispatch.so и вызовы экспортированных функций.
 */
@RunWith(AndroidJUnit4::class)
class CoreSmokeTest {
    @Test
    fun coreVersionAndSchema() {
        assertEquals("0.1.0", coreVersion())
        assertEquals(1, ffiSchemaVersion().toInt())
    }

    @Test
    fun nativeImageLibsLinked() {
        val versions = JSONObject(nativeImageLibsVersions())
        assertTrue(versions.getBoolean("linked"))
        assertTrue("libheif: ${versions.getString("libheif")}", versions.getString("libheif").startsWith("1.23"))
        assertTrue("libde265: ${versions.getString("libde265")}", versions.getString("libde265").startsWith("1.0"))
        assertTrue("libavif: ${versions.getString("libavif")}", versions.getString("libavif").startsWith("1.4"))
        assertTrue("libraw: ${versions.getString("libraw")}", versions.getString("libraw").contains("0.22"))
        assertTrue("libaom: ${versions.getString("libaom")}", versions.getString("libaom").contains("3.15"))
        assertTrue("ultrahdr: encoder not created", versions.getBoolean("ultrahdr_encoder_ok"))
    }

    @Test
    fun nativeImageProbeAndDecode() {
        val cache = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext.cacheDir
        val avifFile = java.io.File(cache, "core-smoke-${System.nanoTime()}.avif")
        val pamFile = java.io.File(cache, "core-smoke-${System.nanoTime()}.pam")
        val badHeic = java.io.File(cache, "core-smoke-${System.nanoTime()}.heic")
        val badPam = java.io.File(cache, "core-smoke-${System.nanoTime()}-bad.pam")
        try {
            avifFile.writeBytes(java.util.Base64.getDecoder().decode(SMOKE_AVIF_BASE64))
            val probe = JSONObject(
                nativeImageProbe(JSONObject().put("path", avifFile.absolutePath).toString()),
            )
            assertEquals("avif", probe.getString("format"))
            assertEquals(64, probe.getInt("width"))
            assertEquals(48, probe.getInt("height"))
            assertFalse(probe.getBoolean("ultra_hdr"))
            assertTrue(probe.getBoolean("decodable"))

            val request = JSONObject()
                .put("input_path", avifFile.absolutePath)
                .put("output_path", pamFile.absolutePath)
                .put("max_pixels", 1_000_000)
            val decoded = JSONObject(nativeImageDecodeToPam(request.toString()))
            assertEquals("avif", decoded.getString("format"))
            assertEquals(64, decoded.getInt("width"))
            assertEquals(48, decoded.getInt("height"))
            assertTrue(decoded.getInt("bytes_written") > 100)
            assertTrue(decoded.getBoolean("rgba"))
            val header = String(pamFile.readBytes(), 0, 32, Charsets.US_ASCII)
            assertTrue("PAM header: $header", header.startsWith("P7\nWIDTH 64\nHEIGHT 48\n"))

            badHeic.writeBytes(byteArrayOf(1, 2, 3, 4))
            var failure: FfiException.Failure? = null
            try {
                nativeImageDecodeToPam(
                    JSONObject().put("input_path", badHeic.absolutePath)
                        .put("output_path", badPam.absolutePath).toString(),
                )
            } catch (error: FfiException.Failure) {
                failure = error
            }
            assertNotNull("ожидалась типизированная ошибка для битого HEIC", failure)
            assertTrue(
                "код ошибки: ${failure?.code}",
                failure?.code in setOf("engine", "invalid_settings", "unsupported"),
            )
        } finally {
            avifFile.delete()
            pamFile.delete()
            badHeic.delete()
            badPam.delete()
        }
    }

    @Test
    fun scannerIndexQueryClear() {
        val batch = JSONArray()
            .put(
                JSONObject().put("id", "p1").put("kind", "photo").put("display_name", "photo1.jpg")
                    .put("folder", "Pictures/1").put("bucket", "1").put("size_bytes", 1000)
                    .put("format", "jpg").put("mime", "image/jpeg")
                    .put("width", 640).put("height", 480)
                    .put("features", JSONArray().put("ultra_hdr_gainmap")),
            )
            .put(
                JSONObject().put("id", "v1").put("kind", "video").put("display_name", "video1.mp4")
                    .put("folder", "Movies/2").put("bucket", "2").put("size_bytes", 5000)
                    .put("format", "mp4").put("mime", "video/mp4").put("duration_ms", 3000),
            )

        val ingest = JSONObject(ingestMedia(batch.toString()))
        assertEquals(2, ingest.getInt("indexed"))
        assertEquals(2, ingest.getInt("total"))

        // Повторный ingest того же id обновляет запись, а не дублирует.
        val upsert = JSONObject(
            ingestMedia(
                JSONArray().put(
                    JSONObject().put("id", "p1").put("kind", "photo").put("size_bytes", 2000)
                        .put("format", "jpg").put("folder", "Pictures/1").put("bucket", "1"),
                ).toString(),
            ),
        )
        assertEquals(1, upsert.getInt("indexed"))
        assertEquals(2, upsert.getInt("total"))

        val photos = JSONObject(querySelection("""{"kinds":["photo"]}"""))
        assertEquals(1, photos.getJSONArray("items").length())
        assertEquals(1, photos.getJSONObject("stats").getInt("photos"))
        assertEquals(2000L, photos.getJSONObject("stats").getLong("total_bytes"))

        val videos = JSONObject(querySelection("""{"kinds":["video"],"min_size_bytes":1000}"""))
        assertEquals(1, videos.getJSONArray("items").length())
        assertEquals("v1", videos.getJSONArray("items").getJSONObject(0).getString("id"))

        val stats = JSONObject(indexStats())
        assertEquals(2, stats.getInt("count"))
        assertEquals(2, stats.getInt("photos") + stats.getInt("videos"))

        val cleared = JSONObject(clearIndex())
        assertEquals(2, cleared.getInt("cleared"))
        assertEquals(0, JSONObject(indexStats()).getInt("count"))
    }

    @Test
    fun featuresCountersAndBlocks() {
        val photoItem = JSONObject().put("id", "p1").put("kind", "photo").put("size_bytes", 1000)
            .put("features", JSONArray().put("motion_photo").put("gps_location"))
        val request = JSONObject()
            .put("items", JSONArray().put(photoItem))
            .put("output", JSONObject().put("kind", "photo").put("codec", "webp"))
            .put("policies", JSONObject())
        val plan = JSONObject(featureSummary(request.toString()))
        assertFalse(plan.getBoolean("allowed"))
        assertEquals(1, plan.getInt("total_files"))
        assertEquals("p1", plan.getJSONArray("blocked_file_ids").getString(0))
        assertEquals("motion_photo", plan.getJSONArray("blocked_features").getString(0))

        val motion = entry(plan, "motion_photo")
        assertEquals(1, motion.getInt("present_count"))
        assertEquals(1, motion.getInt("total_count"))
        assertEquals("incompatible", motion.getString("compat"))
        assertEquals("preserve", motion.getString("policy"))
        assertEquals("blocked", motion.getString("outcome"))
        assertTrue(motion.getBoolean("available"))
        assertEquals("preserved", entry(plan, "gps_location").getString("outcome"))

        val photoRequest = JSONObject()
            .put("items", JSONArray().put(photoItem))
            .put("settings", JSONObject().put("codec", "webp").put("strip_gps", true))
        val photoPlan = JSONObject(resolvePhotoFeatures(photoRequest.toString()))
        val gps = entry(photoPlan, "gps_location")
        assertEquals("remove", gps.getString("policy"))
        assertEquals("removed", gps.getString("outcome"))

        val videoItem = JSONObject().put("id", "v1").put("kind", "video").put("size_bytes", 5000)
            .put("features", JSONArray().put("hdr10"))
        val tenBit = JSONObject()
            .put("items", JSONArray().put(videoItem))
            .put(
                "settings",
                JSONObject().put("encoder", "svt_av1").put("container", "mp4")
                    .put("rate", JSONObject().put("mode", "crf").put("crf", 28))
                    .put("bit_depth", "ten"),
            )
        val tenPlan = JSONObject(resolveVideoFeatures(tenBit.toString()))
        assertTrue(tenPlan.getBoolean("allowed"))
        assertEquals("convertible", entry(tenPlan, "hdr10").getString("compat"))

        val eightBit = JSONObject(tenBit.toString()).put(
            "settings",
            JSONObject().put("encoder", "svt_av1").put("container", "mp4")
                .put("rate", JSONObject().put("mode", "crf").put("crf", 28))
                .put("bit_depth", "eight"),
        )
        val eightPlan = JSONObject(resolveVideoFeatures(eightBit.toString()))
        assertFalse(eightPlan.getBoolean("allowed"))
        assertEquals("blocked", entry(eightPlan, "hdr10").getString("outcome"))
    }

    @Test
    fun layoutMirrorsSourceFolders() {
        val items = JSONArray()
            .put(
                JSONObject().put("id", "p1").put("kind", "photo").put("display_name", "a.jpg")
                    .put("folder", "Pictures/1").put("bucket", "1").put("root_folder", "Pictures")
                    .put("size_bytes", 1000).put("format", "jpg"),
            )
            .put(
                JSONObject().put("id", "v1").put("kind", "video").put("display_name", "b.mp4")
                    .put("folder", "Movies/2").put("bucket", "2").put("root_folder", "Movies")
                    .put("size_bytes", 5000).put("format", "mp4"),
            )
        val request = JSONObject()
            .put("items", items)
            .put("layout", JSONObject().put("policy", "mirror_source"))
            .put("photo_extension", "webp")
            .put("video_extension", "mp4")
        val plan = JSONObject(planLayout(request.toString()))
        val entries = plan.getJSONArray("entries")
        assertEquals(2, entries.length())
        assertEquals("1/a.webp", entries.getJSONObject(0).getString("relative_path"))
        assertEquals("2/b.mp4", entries.getJSONObject(1).getString("relative_path"))
        assertTrue(plan.getJSONArray("folders").length() >= 2)

        val bad = JSONObject(request.toString()).put("photo_extension", "")
        expectFailure("invalid_settings") { planLayout(bad.toString()) }
    }

    @Test
    fun powerThermalFlowAndSoc() {
        assertEquals(1, powerThreads(1u.toUByte(), 8u).toInt())
        assertEquals(4, powerThreads(3u.toUByte(), 8u).toInt())
        assertEquals(8, powerThreads(5u.toUByte(), 8u).toInt())
        assertEquals(listOf(1u, 2u, 4u, 6u, 8u), powerThreadsTable(8u))
        expectFailure("invalid_settings") { powerThreads(0u.toUByte(), 8u) }
        expectFailure("invalid_settings") { powerThreads(6u.toUByte(), 8u) }
        expectFailure("invalid_settings") { powerThreadsTable(0u) }

        val cool = JSONObject(computePhotoFlow(flowInput(350).put("queued_photos", 6).toString()))
        assertEquals(4, cool.getInt("workers"))
        assertEquals(1, cool.getInt("threads_per_worker"))
        assertFalse(cool.getBoolean("thermal_paused"))

        val warm = JSONObject(computePhotoFlow(flowInput(440).put("queued_photos", 6).toString()))
        assertEquals(2, warm.getInt("workers"))

        val paused = JSONObject(
            computePhotoFlow(flowInput(350).put("queued_photos", 6).put("thermal_paused", true).toString()),
        )
        assertEquals(0, paused.getInt("workers"))
        assertEquals("thermal_pause", paused.getString("limiting_factor"))

        val smartOff = JSONObject(
            computePhotoFlow(flowInput(350).put("queued_photos", 6).put("smart_enabled", false).toString()),
        )
        assertEquals(1, smartOff.getInt("workers"))
        assertEquals(4, smartOff.getInt("threads_per_worker"))
        assertEquals("smart_off", smartOff.getString("limiting_factor"))

        expectFailure("invalid_settings") {
            computePhotoFlow(flowInput(350).put("queued_photos", 1).put("logical_cores", 0).toString())
        }

        val elite = JSONObject(resolveSocProfile(eliteSocJson()))
        assertEquals("snapdragon8_elite", elite.getString("profile"))
        assertEquals("fast", elite.getJSONObject("tuning").getString("recommended_power_mode"))
        assertEquals(6, elite.getJSONObject("tuning").getInt("max_photo_workers"))
        val eliteLevels = elite.getJSONObject("thread_plan").getJSONArray("levels")
        assertEquals(5, eliteLevels.length())
        assertEquals(8, eliteLevels.getJSONObject(4).getInt("threads"))

        val gen3 = JSONObject(resolveSocProfile("""{"soc_model":"SM8650","logical_cores":8}"""))
        assertEquals("snapdragon8_gen3", gen3.getString("profile"))
        assertEquals(4, gen3.getJSONObject("tuning").getInt("max_photo_workers"))

        val generic = JSONObject(resolveSocProfile("""{"soc_model":"unknown","logical_cores":4}"""))
        assertEquals("generic", generic.getString("profile"))
        assertEquals("balanced", generic.getJSONObject("tuning").getString("recommended_power_mode"))

        assertEquals("snapdragon8_elite", JSONTokener(detectSocProfile("""{"soc_model":"SM8750"}""")).nextValue())
    }

    @Test
    fun estimateAndPreflight() {
        val item = JSONObject().put("id", "p1").put("kind", "photo").put("size_bytes", 10_000_000L)
            .put("width", 4000).put("height", 3000)
        val settings = JSONObject().put("codec", "webp").put("quality", 80).put("effort", 4)
        val estimateRequest = JSONObject()
            .put("items", JSONArray().put(item))
            .put("settings", settings)
        val estimate = JSONObject(estimatePhoto(estimateRequest.toString()))
        val itemEstimate = estimate.getJSONArray("items").getJSONObject(0)
        assertTrue(itemEstimate.getLong("low_bytes") <= itemEstimate.getLong("high_bytes"))
        assertTrue(estimate.getLong("total_low_bytes") <= estimate.getLong("total_expected_bytes"))
        assertTrue(estimate.getLong("total_expected_bytes") <= estimate.getLong("total_high_bytes"))

        val target = JSONObject().put("kind", "photo").put("settings", settings)
        val tight = JSONObject(
            preflight(
                JSONObject().put("items", JSONArray().put(item)).put("target", target)
                    .put("free_bytes", 1000).put("reserve_bytes", 0).toString(),
            ),
        )
        assertEquals("not_enough", tight.getString("status"))
        assertFalse(tight.getBoolean("can_proceed"))

        val enough = JSONObject(
            preflight(
                JSONObject().put("items", JSONArray().put(item)).put("target", target)
                    .put("free_bytes", 10_000_000_000L).put("reserve_bytes", 0).toString(),
            ),
        )
        assertEquals("enough", enough.getString("status"))
        assertTrue(enough.getBoolean("can_proceed"))

        expectFailure("invalid_settings") {
            estimatePhoto("""{"items":[],"settings":{"codec":"jpeg","quality":0}}""")
        }
    }

    @Test
    fun jobControlPauseResumeThermalPower() {
        val jobId = "smoke-job-${System.nanoTime()}"
        val events = CopyOnWriteArrayList<String>()
        setProgressListener(
            object : ProgressListener {
                override fun onEvent(eventJson: String) {
                    events.add(eventJson)
                }
            },
        )
        val items = JSONArray()
            .put(
                JSONObject()
                    .put("media", JSONObject().put("id", "p1").put("kind", "photo").put("size_bytes", 1000))
                    .put("relative_output_path", "1/a.webp"),
            )
            .put(
                JSONObject()
                    .put("media", JSONObject().put("id", "v1").put("kind", "video").put("size_bytes", 5000))
                    .put("relative_output_path", "2/b.mp4"),
            )
        val runPolicy = JSONObject()
            .put("max_concurrency", 1).put("charging_only", false).put("min_battery_percent", 15)
            .put("max_fgs_minutes", 360).put("power_mode", "balanced").put("smart_photo_parallelism", true)
        val request = JSONObject()
            .put("job_id", jobId)
            .put("created_at_ms", 1_700_000_000_000L)
            .put("output_root", "/tmp/shrink-smoke")
            .put("items", items)
            .put("run_policy", runPolicy)
            .put("thermal_policy", thermalPolicyJson())
            .put("photo_flow_input", flowInput(350).put("queued_photos", 2))

        val started = JSONObject(startJob(request.toString()))
        assertEquals(jobId, started.getString("job_id"))
        assertTrue(started.getBoolean("changed"))
        assertEquals("running", started.getJSONObject("manifest").getString("state"))
        assertTrue(started.getJSONObject("flow_decision").getInt("workers") > 0)
        assertTrue(events.isNotEmpty())
        val startEvent = JSONObject(events.last())
        for (key in listOf(
            "overall_percent", "flow_decision", "active_workers", "parallel_workers",
            "pause_reason", "thermal_temp_c", "resumed", "job_state",
        )) {
            assertTrue("в событии нет ключа $key", startEvent.has(key))
        }
        assertEquals("running", startEvent.getString("job_state"))
        assertEquals(0.0, startEvent.getDouble("overall_percent"), 0.001)
        assertEquals(0, startEvent.getInt("active_workers"))

        // Пауза/возобновление пользователя.
        val paused = JSONObject(pauseJob(jobId))
        assertTrue(paused.getBoolean("changed"))
        assertEquals("paused", paused.getJSONObject("manifest").getString("state"))
        assertTrue(paused.getJSONObject("manifest").getBoolean("user_paused"))
        val pauseEvent = JSONObject(events.last())
        assertEquals("paused", pauseEvent.getString("state"))
        assertEquals("user", pauseEvent.getString("pause_reason"))
        assertEquals(0, pauseEvent.getJSONObject("flow_decision").getInt("workers"))
        assertEquals(0, pauseEvent.getInt("parallel_workers"))
        assertFalse(JSONObject(pauseJob(jobId)).getBoolean("changed"))

        val resumed = JSONObject(resumeJob(jobId))
        assertTrue(resumed.getBoolean("changed"))
        assertEquals("running", resumed.getJSONObject("manifest").getString("state"))
        assertTrue(JSONObject(events.last()).getBoolean("resumed"))
        assertFalse(JSONObject(resumeJob(jobId)).getBoolean("changed"))

        // Температурная пауза и автогистерезис (stop 45, авто-возобновление 42).
        val heat = JSONObject(thermalEvent(455))
        assertEquals("pause", heat.getString("decision"))
        assertTrue(heat.getBoolean("thermal_paused"))
        assertEquals(45.5, heat.getDouble("thermal_temp_c"), 0.001)
        assertEquals(jobId, heat.getJSONArray("changed_job_ids").getString(0))
        val heatedManifest = JSONObject(jobManifest(jobId))
        assertEquals("paused", heatedManifest.getString("state"))
        assertTrue(heatedManifest.getBoolean("thermal_hold"))
        assertFalse(heatedManifest.getBoolean("user_paused"))
        assertEquals("thermal", heatedManifest.getString("pause_reason"))
        val heatEvent = JSONObject(events.last())
        assertEquals("thermal", heatEvent.getString("pause_reason"))
        assertEquals(45.5, heatEvent.getDouble("thermal_temp_c"), 0.001)
        assertEquals(0, heatEvent.getJSONObject("flow_decision").getInt("workers"))
        assertEquals(0, heatEvent.getInt("parallel_workers"))

        val stay = JSONObject(thermalEvent(452))
        assertEquals("stay", stay.getString("decision"))
        assertEquals(0, stay.getJSONArray("changed_job_ids").length())

        val cool = JSONObject(thermalEvent(420))
        assertEquals("resume", cool.getString("decision"))
        assertFalse(cool.getBoolean("thermal_paused"))
        assertTrue(JSONObject(events.last()).getBoolean("resumed"))
        val cooledManifest = JSONObject(jobManifest(jobId))
        assertEquals("running", cooledManifest.getString("state"))
        assertFalse(cooledManifest.getBoolean("thermal_hold"))

        // Авто-возобновление по температуре не снимает пользовательскую паузу.
        pauseJob(jobId)
        assertEquals("pause", JSONObject(thermalEvent(460)).getString("decision"))
        val coolWhileUser = JSONObject(thermalEvent(420))
        assertEquals("resume", coolWhileUser.getString("decision"))
        val userPausedManifest = JSONObject(jobManifest(jobId))
        assertEquals("paused", userPausedManifest.getString("state"))
        assertTrue(userPausedManifest.getBoolean("user_paused"))
        assertFalse(userPausedManifest.getBoolean("thermal_hold"))
        assertFalse(JSONObject(events.last()).getBoolean("resumed"))
        val resumedUser = JSONObject(resumeJob(jobId))
        assertEquals("running", resumedUser.getJSONObject("manifest").getString("state"))
        assertTrue(JSONObject(events.last()).getBoolean("resumed"))

        // Ступень мощности.
        val power = JSONObject(setPowerMode(5u.toUByte()))
        assertEquals("maximum", power.getString("power_mode"))
        assertEquals(5, power.getInt("number"))
        assertEquals(jobId, power.getJSONArray("changed_job_ids").getString(0))
        assertEquals("maximum", JSONObject(events.last()).getString("power_mode"))
        expectFailure("invalid_settings") { setPowerMode(0u.toUByte()) }

        // Список, снимок, отмена.
        val jobs = JSONArray(listJobs())
        var listed = false
        for (index in 0 until jobs.length()) {
            if (jobs.getJSONObject(index).getString("job_id") == jobId) listed = true
        }
        assertTrue("задание $jobId должно быть в listJobs", listed)
        assertFalse(JSONObject(jobSnapshot(jobId)).getBoolean("changed"))
        val cancelled = JSONObject(cancelJob(jobId))
        assertEquals("cancelled", cancelled.getJSONObject("manifest").getString("state"))
        val cancelledItems = cancelled.getJSONObject("manifest").getJSONArray("items")
        for (index in 0 until cancelledItems.length()) {
            assertEquals("cancelled", cancelledItems.getJSONObject(index).getString("state"))
        }
        assertFalse(JSONObject(cancelJob(jobId)).getBoolean("changed"))
        assertTrue(JSONObject(clearProgressListener()).getBoolean("cleared"))
    }

    @Test
    fun coreBridgeRulesAndProbeFeatures() {
        // Ступени мощности/потоки — из Rust (шаг 25.1).
        assertEquals(4, CoreBridge.powerThreads(3, 8))
        assertEquals(1, CoreBridge.powerThreads(1, 8))
        val auto = CoreBridge.thermalStatus(
            ThermalConfig(enabled = false, stopC = 33, resumeOverride = false, resumeC = 42),
        )
        assertTrue(auto.valid)
        assertEquals(32, auto.resumeCelsius)
        val invalid = CoreBridge.thermalStatus(
            ThermalConfig(enabled = true, stopC = 45, resumeOverride = true, resumeC = 45),
        )
        assertFalse(invalid.valid)

        val photo = MediaEntry(
            id = 1L,
            uri = android.net.Uri.parse("content://media/external/images/media/1"),
            kind = MediaKind.PHOTO,
            name = "a.jpg",
            folder = "Pictures/1",
            bucket = "1",
            dateMs = 1_700_000_000_000L,
            sizeBytes = 1_000_000L,
            width = 640,
            height = 480,
            durationMs = 0L,
            mime = "image/jpeg",
            format = "jpg",
        )
        val settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig())
        val flow = CoreBridge.photoFlow(
            settings, 8, 4L * 1024 * 1024 * 1024, null, 6, 12_000_000L,
            PhotoConfig(), SocProfile.GENERIC, false,
        )
        assertEquals(4, flow.workers)
        assertEquals(1, flow.threadsPerWorker)
        assertTrue("reason: ${flow.reason}", flow.reason.isNotEmpty())

        val layout = CoreBridge.layoutPlan(listOf(photo), PhotoConfig(), VideoConfig())
        assertEquals(null, layout.error)
        assertEquals(1, layout.entries.size)
        assertEquals("1/a.jxl", layout.entries[0].relativePath)
        assertEquals("a.jxl", layout.entries[0].fileName)
        assertEquals("1", layout.entries[0].targetFolder)

        // G5.3: calibration asset загружается в FFI и реально меняет прогноз.
        val appContext = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext
        assertFalse(CoreBridge.clearCalibration().calibrated)
        val defaultEstimate = CoreBridge.estimateSelection(
            listOf(photo), emptyList(), PhotoConfig(codec = PhotoCodec.JXL, quality = 90), VideoConfig(),
        )
        assertEquals(null, defaultEstimate.error)
        val loadedCalibration = CoreBridge.loadCalibrationAsset(appContext)
        assertTrue("calibration asset не загружен: ${loadedCalibration.error}", loadedCalibration.calibrated)
        assertEquals(null, loadedCalibration.error)
        assertTrue("samples=${loadedCalibration.samples}", loadedCalibration.samples >= 30)
        val calibratedEstimate = CoreBridge.estimateSelection(
            listOf(photo), emptyList(), PhotoConfig(codec = PhotoCodec.JXL, quality = 90), VideoConfig(),
        )
        assertEquals(null, calibratedEstimate.error)
        assertTrue(
            "калибровка должна влиять на прогноз: default=${defaultEstimate.expected} calibrated=${calibratedEstimate.expected}",
            calibratedEstimate.expected != defaultEstimate.expected,
        )
        assertTrue(calibratedEstimate.low <= calibratedEstimate.expected && calibratedEstimate.expected <= calibratedEstimate.high)

        val estimate = CoreBridge.estimateSelection(
            listOf(photo), emptyList(), PhotoConfig(), VideoConfig(),
        )
        assertEquals(null, estimate.error)
        assertTrue(estimate.expected > 0)
        assertTrue(estimate.low <= estimate.expected && estimate.expected <= estimate.high)

        val plan = CoreBridge.photoFeaturePlan(
            listOf(photo), mapOf(1L to listOf("motion_photo")),
            PhotoConfig(codec = PhotoCodec.WEBP), emptyMap(),
        )
        assertEquals(null, plan.error)
        assertFalse(plan.allowed)
        val motion = plan.entries.first { it.feature == "motion_photo" }
        assertEquals(1, motion.present)
        assertEquals(1, motion.total)
        assertEquals("incompatible", motion.compatible)
        assertEquals("blocked", motion.outcome)
        assertTrue(motion.available)

        // Probe_features FFI: реальный AVIF из фикстуры + JPEG с маркерами через путь.
        val cache = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext.cacheDir
        val avif = java.io.File(cache, "probe-smoke-${System.nanoTime()}.avif")
        val jpeg = java.io.File(cache, "probe-smoke-${System.nanoTime()}.jpg")
        try {
            avif.writeBytes(java.util.Base64.getDecoder().decode(SMOKE_AVIF_BASE64))
            val avifProbe = JSONObject(
                probeFeatures(
                    JSONObject().put("media_id", "av").put("kind", "photo")
                        .put("path", avif.absolutePath).toString(),
                ),
            )
            assertEquals("avif", avifProbe.getJSONObject("probe").getString("format"))
            assertEquals(64, avifProbe.getJSONObject("probe").getInt("width"))
            assertEquals(48, avifProbe.getJSONObject("probe").getInt("height"))
            assertEquals(8, avifProbe.getJSONObject("probe").getInt("bit_depth"))

            fun segment(marker: Int, payload: ByteArray): ByteArray {
                val len = payload.size + 2
                return byteArrayOf(0xFF.toByte(), marker.toByte(), (len shr 8).toByte(), len.toByte()) + payload
            }
            val exifPayload = "Exif\u0000\u0000".toByteArray() +
                "II*\u0000".toByteArray() +
                byteArrayOf(8, 0, 0, 0, 1, 0, 0x25, 0x88.toByte(), 4, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
            val xmpPayload = (
                "http://ns.adobe.com/xap/1.0/\u0000" +
                    "<x:xmpmeta><rdf:Description hdrgm:Version=\"1.0\" GCamera:MotionPhoto=\"1\"/></x:xmpmeta>"
                ).toByteArray()
            val iccPayload = ("ICC_PROFILE\u0000" + "smoke-icc").toByteArray()
            val jpegBytes = byteArrayOf(0xFF.toByte(), 0xD8.toByte()) +
                segment(0xE1, exifPayload) + segment(0xE1, xmpPayload) + segment(0xE2, iccPayload) +
                byteArrayOf(0xFF.toByte(), 0xD9.toByte())
            jpeg.writeBytes(jpegBytes)
            val jpegProbe = JSONObject(
                probeFeatures(
                    JSONObject().put("kind", "photo").put("path", jpeg.absolutePath).toString(),
                ),
            )
            val features = mutableSetOf<String>()
            val arr = jpegProbe.getJSONArray("features")
            for (i in 0 until arr.length()) features += arr.getString(i)
            assertTrue("features=$features", features.containsAll(
                setOf("motion_photo", "ultra_hdr_gainmap", "icc_profile", "exif_xmp", "gps_location"),
            ))

            val missing = JSONObject().put("kind", "photo")
                .put("path", java.io.File(cache, "no-such-${System.nanoTime()}.jpg").absolutePath)
                .toString()
            expectFailure("io") { probeFeatures(missing) }
        } finally {
            avif.delete()
            jpeg.delete()
        }
    }

    @Test
    fun androidRunnerConvertsPhotoAndVideo() {
        val context = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().targetContext
        val cache = context.cacheDir
        val stamp = System.nanoTime()
        val photoIn = java.io.File(cache, "runner-in-$stamp.png")
        val videoIn = java.io.File(cache, "runner-in-$stamp.mp4")
        val outRoot = java.io.File(cache, "runner-out-$stamp")
        val photoEntry = MediaEntry(
            id = 9101L,
            uri = android.net.Uri.parse("content://shrink.test/photo/9101"),
            kind = MediaKind.PHOTO,
            name = "runner_photo.png",
            folder = "Pictures/1",
            bucket = "1",
            dateMs = 1_700_000_000_000L,
            sizeBytes = photoIn.length(),
            width = 32,
            height = 24,
            durationMs = 0L,
            mime = "image/png",
            format = "png",
        )
        val videoEntry = MediaEntry(
            id = 9102L,
            uri = android.net.Uri.parse("content://shrink.test/video/9102"),
            kind = MediaKind.VIDEO,
            name = "runner_video.mp4",
            folder = "Movies/2",
            bucket = "2",
            dateMs = 1_700_000_000_000L,
            sizeBytes = videoIn.length(),
            width = 32,
            height = 24,
            durationMs = 600L,
            mime = "video/mp4",
            format = "mp4",
        )
        val photoCfg = PhotoConfig(codec = PhotoCodec.WEBP, quality = 80, effort = 4)
        val videoCfg = VideoConfig(
            encoder = VideoEncoder.SVT_AV1,
            container = VideoContainer.MP4,
            crf = 45,
            preset = 10,
            tenBit = false,
            filmGrain = 0,
            denoise = 0,
            sharpen = 0,
            deband = false,
            audio = AudioCodec.COPY,
        )
        val settings = AppSettings(powerMode = 3, smartPhoto = true, thermal = ThermalConfig())
        val events = java.util.concurrent.CopyOnWriteArrayList<String>()
        val listener = object : ProgressListener {
            override fun onEvent(eventJson: String) {
                events.add(eventJson)
            }
        }
        try {
            photoIn.writeBytes(java.util.Base64.getDecoder().decode(RUNNER_PHOTO_PNG_BASE64))
            videoIn.writeBytes(java.util.Base64.getDecoder().decode(RUNNER_VIDEO_MP4_BASE64))
            val sizedEntries = listOf(photoEntry.copy(sizeBytes = photoIn.length()), videoEntry.copy(sizeBytes = videoIn.length()))
            val sizedPlan = ConversionPlan(sizedEntries, photoCfg, videoCfg, settings, emptyMap())
            val layout = CoreBridge.layoutPlan(sizedEntries, photoCfg, videoCfg)
            assertEquals(null, layout.error)
            assertEquals(2, layout.entries.size)
            assertTrue(CoreBridge.setProgressListener(listener))
            val am = context.getSystemService(android.content.Context.ACTIVITY_SERVICE) as android.app.ActivityManager
            val mem = android.app.ActivityManager.MemoryInfo()
            am.getMemoryInfo(mem)
            val started = CoreBridge.startConversionJob(
                "smoke-runner-$stamp",
                sizedEntries,
                mapOf(photoEntry.id to photoIn, videoEntry.id to videoIn),
                layout.entries,
                outRoot,
                Engine.ffmpeg(context).absolutePath,
                sizedPlan,
                8,
                mem.availMem,
                null,
                32L * 24L,
            )
            assertEquals(null, started.error)
            var manifest: JSONObject? = null
            val deadline = System.currentTimeMillis() + 90_000L
            while (System.currentTimeMillis() < deadline) {
                val snapshot = CoreBridge.jobSnapshot(started.jobId)
                assertTrue("jobSnapshot error: ${snapshot.error}", snapshot.ok)
                val m = snapshot.payload?.optJSONObject("manifest")
                if (m != null) {
                    manifest = m
                    val state = m.optString("state", "")
                    if (state in setOf("completed", "partially_completed", "failed", "cancelled")) break
                }
                Thread.sleep(150)
            }
            assertNotNull("манифест задания не получен", manifest)
            assertEquals("manifest=$manifest events=$events", "completed", manifest?.optString("state"))
            val items = manifest?.optJSONArray("items")
            assertNotNull(items)
            for (i in 0 until items!!.length()) {
                val item = items.getJSONObject(i)
                assertEquals("item=$item", "succeeded", item.optString("state"))
                assertTrue(item.optLong("actual_bytes") > 0L)
            }
            assertTrue(java.io.File(outRoot, "1/runner_photo.webp").isFile)
            assertTrue(java.io.File(outRoot, "2/runner_video.mp4").isFile)
            val stagingLeftovers = outRoot.walkTopDown().filter { it.name.contains(".shrink-part") }.toList()
            assertTrue("staging leftovers: $stagingLeftovers", stagingLeftovers.isEmpty())
            assertTrue("нет событий раннера", events.isNotEmpty())
            assertTrue("нет события succeeded в events=$events", events.any { it.contains("\"succeeded\"") })
            // Повторный cancel терминального задания — changed=false.
            val cancelled = CoreBridge.cancelJob(started.jobId)
            assertNull(cancelled.error)
        } finally {
            CoreBridge.clearProgressListener()
            outRoot.deleteRecursively()
            photoIn.delete()
            videoIn.delete()
        }
    }

    private fun entry(plan: JSONObject, feature: String): JSONObject {
        val entries = plan.getJSONArray("entries")
        for (index in 0 until entries.length()) {
            val entry = entries.getJSONObject(index)
            if (entry.getString("feature") == feature) return entry
        }
        throw AssertionError("нет записи для дополнения $feature")
    }

    private fun expectFailure(expectedCode: String, block: () -> Unit) {
        var thrown: FfiException.Failure? = null
        try {
            block()
        } catch (error: FfiException.Failure) {
            thrown = error
        }
        assertNotNull("ожидалась ошибка $expectedCode", thrown)
        assertEquals(expectedCode, thrown?.code)
    }

    private fun thermalPolicyJson(): JSONObject = JSONObject()
        .put("enabled", true)
        .put("stop_celsius", 45)
        .put("resume_override_enabled", false)
        .put("resume_celsius", 42)

    private fun flowInput(tempTenths: Int): JSONObject = JSONObject()
        .put("smart_enabled", true)
        .put("power_mode", "balanced")
        .put("logical_cores", 8)
        .put("available_ram_bytes", 8_589_934_592L)
        .put("current_temp_tenths", tempTenths)
        .put("thermal_policy", thermalPolicyJson())
        .put("thermal_paused", false)
        .put("soc_profile", "generic")
        .put("queued_photos", 1)
        .put(
            "worker_cost",
            JSONObject().put("bytes_per_pixel", 8.0)
                .put("fixed_bytes", 67_108_864L).put("pixels", 12_000_000L),
        )

    private fun eliteSocJson(): String =
        """{"soc_model":"SM8750","hardware":"qcom","board":"sun","manufacturer":"Qualcomm","logical_cores":8,"max_freq_khz":[],"capacities":[]}"""
}
