//! Контрактные unit-тесты FFI-слоя.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Value, json};

use shrink_core::{
    AudioCodec, AudioSettings, BitDepth, Container, FeatureCompat, FeatureId, FeatureOutcome,
    FeaturePlan, FeaturePolicy, MediaItem, MediaKind, OutputProfile, PhotoCodec, PhotoSettings,
    VideoRate, VideoSettings,
};
use shrink_estimate::{Preflight, PreflightStatus, SelectionEstimate};
use shrink_pipeline::{
    FlowLimit, ItemState, JobManifest, JobState, LayoutPlan, LayoutRequest, OutputLayoutConfig,
    PauseReason, PhotoFlowDecision, PhotoFlowInput, PhotoWorkerCost, PowerMode, RunPolicy, SocInfo,
    SocProfile, ThermalPolicy,
};

// ---------------------------------------------------------------------------
// Общие помощники
// ---------------------------------------------------------------------------

static SCANNER_LOCK: Mutex<()> = Mutex::new(());
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn parse_value(output: &str) -> Value {
    serde_json::from_str(output).unwrap()
}

fn items_json(items: &[MediaItem]) -> Value {
    serde_json::to_value(items).unwrap()
}

fn expect_err<T: std::fmt::Debug>(
    result: Result<T, crate::api::FfiError>,
    expected_code: &str,
) -> crate::api::FfiError {
    match result {
        Ok(value) => panic!("ожидалась ошибка {expected_code}, получено {value:?}"),
        Err(error) => {
            assert_eq!(
                error.code(),
                expected_code,
                "неожиданный код ошибки; message: {}",
                error.message()
            );
            assert!(!error.message().is_empty());
            error
        }
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "ожидалось {expected}, получено {actual}"
    );
}

fn media_item(
    id: &str,
    kind: MediaKind,
    display_name: &str,
    format: &str,
    size_bytes: u64,
) -> MediaItem {
    MediaItem {
        id: id.to_owned(),
        uri: format!("content://media/{id}"),
        kind,
        display_name: display_name.to_owned(),
        folder: "Pictures/1".to_owned(),
        bucket: "1".to_owned(),
        capture_date_ms: 1_700_000_000_000,
        date_added_ms: 1_700_000_000_000,
        size_bytes,
        width: 4000,
        height: 3000,
        duration_ms: if kind == MediaKind::Video { 60_000 } else { 0 },
        mime: String::new(),
        format: format.to_owned(),
        root_folder: Some("Pictures".to_owned()),
        companion_uris: Vec::new(),
        features: Vec::new(),
    }
}

fn with_features(mut item: MediaItem, features: &[FeatureId]) -> MediaItem {
    item.features = features.to_vec();
    item
}

// ---------------------------------------------------------------------------
// api: версия, прогноз, preflight
// ---------------------------------------------------------------------------

#[test]
fn api_versions_and_schema() {
    assert_eq!(crate::api::core_version(), shrink_core::core_version());
    assert_eq!(crate::core_version(), shrink_core::core_version());
    assert_eq!(crate::api::ffi_schema_version(), 1);
    assert_eq!(
        crate::api::ffi_schema_version(),
        shrink_core::FFI_SCHEMA_VERSION
    );
}

#[test]
fn api_estimate_photo_and_video() {
    let _guard = crate::api::test_state_lock();
    let photo_a = media_item("p1", MediaKind::Photo, "p1.jpg", "jpg", 4_000_000);
    let photo_b = media_item("p2", MediaKind::Photo, "p2.png", "png", 2_000_000);
    let video = media_item("v1", MediaKind::Video, "v1.mp4", "mp4", 10_000_000);
    let items = vec![photo_a, photo_b, video];

    // ---- фото ----
    let photo_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(PhotoSettings::default()).unwrap(),
    })
    .to_string();
    let photo_output = crate::api::estimate_photo(photo_request).unwrap();
    let photo_estimate: SelectionEstimate = serde_json::from_str(&photo_output).unwrap();
    assert_eq!(photo_estimate.items.len(), 2);
    assert_eq!(photo_estimate.items[0].media_id, "p1");
    assert_eq!(photo_estimate.items[1].media_id, "p2");
    for estimate in &photo_estimate.items {
        assert!(estimate.expected_bytes > 0);
        assert!(estimate.low_bytes <= estimate.expected_bytes);
        assert!(estimate.expected_bytes <= estimate.high_bytes);
    }
    assert_eq!(
        photo_estimate.total_low_bytes,
        photo_estimate
            .items
            .iter()
            .map(|e| e.low_bytes)
            .sum::<u64>()
    );
    assert_eq!(
        photo_estimate.total_expected_bytes,
        photo_estimate
            .items
            .iter()
            .map(|e| e.expected_bytes)
            .sum::<u64>()
    );
    assert_eq!(
        photo_estimate.total_high_bytes,
        photo_estimate
            .items
            .iter()
            .map(|e| e.high_bytes)
            .sum::<u64>()
    );
    assert!(photo_estimate.total_low_bytes <= photo_estimate.total_expected_bytes);
    assert!(photo_estimate.total_expected_bytes <= photo_estimate.total_high_bytes);

    // ---- видео (CRF-модель) ----
    let video_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(VideoSettings::default()).unwrap(),
    })
    .to_string();
    let video_output = crate::api::estimate_video(video_request).unwrap();
    let video_estimate: SelectionEstimate = serde_json::from_str(&video_output).unwrap();
    assert_eq!(video_estimate.items.len(), 1);
    assert_eq!(video_estimate.items[0].media_id, "v1");
    let item_estimate = &video_estimate.items[0];
    assert!(item_estimate.low_bytes <= item_estimate.expected_bytes);
    assert!(item_estimate.expected_bytes <= item_estimate.high_bytes);
    assert_eq!(
        video_estimate.total_expected_bytes,
        item_estimate.expected_bytes
    );

    // ---- видео (target-bitrate: точная формула) ----
    let bitrate_settings = VideoSettings {
        rate: VideoRate::TargetBitrate { kbps: 1000 },
        ..VideoSettings::default()
    };
    let bitrate_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&bitrate_settings).unwrap(),
    })
    .to_string();
    let bitrate_output = crate::api::estimate_video(bitrate_request).unwrap();
    let bitrate_estimate: SelectionEstimate = serde_json::from_str(&bitrate_output).unwrap();
    assert_eq!(bitrate_estimate.items.len(), 1);
    assert_eq!(bitrate_estimate.total_expected_bytes, 8_590_996);
    let expected_total = bitrate_estimate.total_expected_bytes;
    assert!(bitrate_estimate.total_low_bytes <= expected_total);
    assert!(expected_total <= bitrate_estimate.total_high_bytes);
    assert!((expected_total - bitrate_estimate.total_low_bytes) * 100 <= expected_total * 3);
    assert!((bitrate_estimate.total_high_bytes - expected_total) * 100 <= expected_total * 3);

    // ---- невалидные настройки ----
    let bad_photo = PhotoSettings {
        quality: 0,
        ..PhotoSettings::default()
    };
    let bad_photo_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&bad_photo).unwrap(),
    })
    .to_string();
    expect_err(
        crate::api::estimate_photo(bad_photo_request),
        "invalid_settings",
    );

    let bad_video = VideoSettings {
        rate: VideoRate::Crf { crf: 64 },
        ..VideoSettings::default()
    };
    let bad_video_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&bad_video).unwrap(),
    })
    .to_string();
    expect_err(
        crate::api::estimate_video(bad_video_request),
        "invalid_settings",
    );

    // ---- битый JSON ----
    expect_err(
        crate::api::estimate_photo("{not json".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::api::estimate_video("{".to_owned()),
        "invalid_settings",
    );
    expect_err(crate::api::preflight("[]".to_owned()), "invalid_settings");
}

#[test]
fn api_preflight_statuses_and_validation() {
    let _guard = crate::api::test_state_lock();
    let p1 = media_item("p1", MediaKind::Photo, "p1.jpg", "jpg", 2_000_000);
    let p2 = media_item("p2", MediaKind::Photo, "p2.jpg", "jpg", 4_000_000);
    let v1 = media_item("v1", MediaKind::Video, "v1.mp4", "mp4", 100_000_000);
    let items = [p1, p2, v1];
    let photo_settings = serde_json::to_value(PhotoSettings::default()).unwrap();

    // Контрактная форма target: {"kind":"photo","settings":{...}}
    let enough_request = json!({
        "items": items_json(&items),
        "target": {"kind": "photo", "settings": photo_settings},
        "free_bytes": 500_000_000_u64,
        "reserve_bytes": 1_000_000_u64,
    })
    .to_string();
    let enough: Preflight =
        serde_json::from_str(&crate::api::preflight(enough_request).unwrap()).unwrap();
    assert_eq!(enough.selected_count, 2);
    assert_eq!(enough.item_estimates.len(), 2);
    assert_eq!(enough.item_estimates[0].media_id, "p1");
    assert_eq!(enough.item_estimates[1].media_id, "p2");
    assert_eq!(enough.reserve_bytes, 1_000_000);
    assert_eq!(enough.required_bytes, enough.total_high_bytes + 1_000_000);
    assert_eq!(enough.status, PreflightStatus::Enough);
    assert!(enough.can_proceed);
    assert!(enough.total_low_bytes <= enough.total_expected_bytes);
    assert!(enough.total_expected_bytes <= enough.total_high_bytes);
    assert!(!enough.message.is_empty());

    // Впритык: free == required, но > 70% required.
    let tight_request = json!({
        "items": items_json(&items),
        "target": {"kind": "photo", "settings": photo_settings},
        "free_bytes": enough.required_bytes,
        "reserve_bytes": 1_000_000_u64,
    })
    .to_string();
    let tight: Preflight =
        serde_json::from_str(&crate::api::preflight(tight_request).unwrap()).unwrap();
    assert_eq!(tight.status, PreflightStatus::Tight);
    assert!(tight.can_proceed);

    // Мало места: required > free_bytes и резерв по умолчанию 0.
    let low_request = json!({
        "items": items_json(&items),
        "target": {"kind": "photo", "settings": photo_settings},
        "free_bytes": 1000_u64,
    })
    .to_string();
    let low: Preflight =
        serde_json::from_str(&crate::api::preflight(low_request).unwrap()).unwrap();
    assert_eq!(low.status, PreflightStatus::NotEnough);
    assert!(!low.can_proceed);
    assert_eq!(low.reserve_bytes, 0);
    assert_eq!(low.required_bytes, low.total_high_bytes);
    assert!(low.message.contains("Недостаточно"));

    // Резерв по умолчанию (поле reserve_bytes не передано) — Enough.
    let no_reserve_request = json!({
        "items": items_json(&items),
        "target": {"kind": "photo", "settings": photo_settings},
        "free_bytes": 500_000_000_u64,
    })
    .to_string();
    let no_reserve: Preflight =
        serde_json::from_str(&crate::api::preflight(no_reserve_request).unwrap()).unwrap();
    assert_eq!(no_reserve.reserve_bytes, 0);
    assert!(no_reserve.can_proceed);

    // Видео-цель: {"kind":"video","settings":{...}}
    let video_settings = serde_json::to_value(VideoSettings::default()).unwrap();
    let video_request = json!({
        "items": items_json(&items),
        "target": {"kind": "video", "settings": video_settings},
        "free_bytes": 500_000_000_u64,
        "reserve_bytes": 0_u64,
    })
    .to_string();
    let video_preflight: Preflight =
        serde_json::from_str(&crate::api::preflight(video_request).unwrap()).unwrap();
    assert_eq!(video_preflight.selected_count, 1);
    assert_eq!(video_preflight.item_estimates.len(), 1);
    assert_eq!(video_preflight.item_estimates[0].media_id, "v1");
    assert_eq!(video_preflight.status, PreflightStatus::Enough);
    assert!(video_preflight.can_proceed);

    // Невалидные настройки в target → invalid_settings.
    let bad_photo = PhotoSettings {
        quality: 0,
        ..PhotoSettings::default()
    };
    let bad_request = json!({
        "items": items_json(&items),
        "target": {"kind": "photo", "settings": serde_json::to_value(&bad_photo).unwrap()},
        "free_bytes": 1_000_000_000_u64,
    })
    .to_string();
    expect_err(crate::api::preflight(bad_request), "invalid_settings");

    let bad_video = VideoSettings {
        rate: VideoRate::Crf { crf: 64 },
        ..VideoSettings::default()
    };
    let bad_video_request = json!({
        "items": items_json(&items),
        "target": {"kind": "video", "settings": serde_json::to_value(&bad_video).unwrap()},
        "free_bytes": 1_000_000_000_u64,
    })
    .to_string();
    expect_err(crate::api::preflight(bad_video_request), "invalid_settings");

    // Неизвестный kind target.
    expect_err(
        crate::api::preflight(
            json!({"items": [], "target": {"kind": "audio"}, "free_bytes": 1_u64}).to_string(),
        ),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// scanner: ingest/query/stats/clear
// ---------------------------------------------------------------------------

fn scanner_guard() -> MutexGuard<'static, ()> {
    let guard = SCANNER_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = crate::scanner::clear_index().unwrap();
    guard
}

fn sample_scan_item(
    id: &str,
    kind: MediaKind,
    format: &str,
    size: u64,
    folder: &str,
    bucket: &str,
    date: i64,
) -> MediaItem {
    let mut item = media_item(id, kind, &format!("{id}.{format}"), format, size);
    item.folder = folder.to_owned();
    item.bucket = bucket.to_owned();
    item.capture_date_ms = date;
    item.date_added_ms = date;
    item.root_folder = None;
    item
}

#[test]
fn scanner_ingest_upsert_query_and_clear() {
    let _guard = scanner_guard();

    let initial: Value = parse_value(&crate::scanner::clear_index().unwrap());
    assert_eq!(initial, json!({"ok": true, "cleared": 0}));

    let a = sample_scan_item("a", MediaKind::Photo, "jpg", 100, "Pictures/1", "1", 1_000);
    let b = sample_scan_item("b", MediaKind::Photo, "png", 500, "Pictures/2", "2", 2_000);
    let c = sample_scan_item("c", MediaKind::Video, "mp4", 5_000, "Movies/1", "1", 3_000);
    let batch = vec![a, b.clone(), c];
    let ingest = crate::scanner::ingest_media(serde_json::to_string(&batch).unwrap()).unwrap();
    assert_eq!(parse_value(&ingest), json!({"indexed": 3, "total": 3}));

    let stats = parse_value(&crate::scanner::index_stats().unwrap());
    assert_eq!(
        stats,
        json!({"count": 3, "photos": 2, "videos": 1, "total_bytes": 5600})
    );

    // Повторный ingest того же id обновляет запись, не дублируя её.
    let mut updated_b = b;
    updated_b.size_bytes = 900;
    updated_b.display_name = "b-updated.png".to_owned();
    let update_batch = vec![updated_b];
    let update =
        crate::scanner::ingest_media(serde_json::to_string(&update_batch).unwrap()).unwrap();
    assert_eq!(parse_value(&update), json!({"indexed": 1, "total": 3}));

    let stats = parse_value(&crate::scanner::index_stats().unwrap());
    assert_eq!(
        stats,
        json!({"count": 3, "photos": 2, "videos": 1, "total_bytes": 6000})
    );

    // Полный запрос: все элементы, обновлённое значение b не дублируется.
    let all = parse_value(&crate::scanner::query_selection("{}".to_owned()).unwrap());
    assert_eq!(
        all["stats"],
        json!({"count": 3, "photos": 2, "videos": 1, "total_bytes": 6000})
    );
    let all_items = all["items"].as_array().unwrap();
    assert_eq!(all_items.len(), 3);
    let updated_entry = all_items.iter().find(|i| i["id"] == "b").unwrap();
    assert_eq!(updated_entry["size_bytes"], 900);
    assert_eq!(updated_entry["display_name"], "b-updated.png");

    // Фильтр по типу.
    let photos = parse_value(
        &crate::scanner::query_selection(json!({"kinds": ["photo"]}).to_string()).unwrap(),
    );
    assert_eq!(
        photos["stats"],
        json!({"count": 2, "photos": 2, "videos": 0, "total_bytes": 1000})
    );
    let photo_ids: Vec<&str> = photos["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(photo_ids, vec!["a", "b"]);

    // Фильтр по формату.
    let jpg = parse_value(
        &crate::scanner::query_selection(json!({"formats": ["jpg"]}).to_string()).unwrap(),
    );
    assert_eq!(
        jpg["stats"],
        json!({"count": 1, "photos": 1, "videos": 0, "total_bytes": 100})
    );
    assert_eq!(jpg["items"][0]["id"], "a");

    // Фильтр по минимальному размеру.
    let min_size = parse_value(
        &crate::scanner::query_selection(json!({"min_size_bytes": 400}).to_string()).unwrap(),
    );
    assert_eq!(
        min_size["stats"],
        json!({"count": 2, "photos": 1, "videos": 1, "total_bytes": 5900})
    );
    let min_ids: Vec<&str> = min_size["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(min_ids, vec!["b", "c"]);

    // Комбинация типа и размера.
    let photo_min = parse_value(
        &crate::scanner::query_selection(
            json!({"kinds": ["photo"], "min_size_bytes": 400}).to_string(),
        )
        .unwrap(),
    );
    assert_eq!(
        photo_min["stats"],
        json!({"count": 1, "photos": 1, "videos": 0, "total_bytes": 900})
    );
    assert_eq!(photo_min["items"][0]["id"], "b");

    // Очистка индекса.
    let cleared = parse_value(&crate::scanner::clear_index().unwrap());
    assert_eq!(cleared, json!({"ok": true, "cleared": 3}));
    let stats_after = parse_value(&crate::scanner::index_stats().unwrap());
    assert_eq!(
        stats_after,
        json!({"count": 0, "photos": 0, "videos": 0, "total_bytes": 0})
    );
    let empty_query = parse_value(&crate::scanner::query_selection("{}".to_owned()).unwrap());
    assert!(empty_query["items"].as_array().unwrap().is_empty());
    assert_eq!(
        empty_query["stats"],
        json!({"count": 0, "photos": 0, "videos": 0, "total_bytes": 0})
    );
    let cleared_again = parse_value(&crate::scanner::clear_index().unwrap());
    assert_eq!(cleared_again, json!({"ok": true, "cleared": 0}));
}

#[test]
fn scanner_validation_errors() {
    let _guard = scanner_guard();

    expect_err(
        crate::scanner::ingest_media("not-json".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::scanner::ingest_media("{}".to_owned()),
        "invalid_settings",
    );

    let empty_id = media_item("", MediaKind::Photo, "x.jpg", "jpg", 10);
    expect_err(
        crate::scanner::ingest_media(serde_json::to_string(&vec![empty_id]).unwrap()),
        "invalid_settings",
    );

    let mut blank_id = media_item("temp", MediaKind::Photo, "x.jpg", "jpg", 10);
    blank_id.id = "   ".to_owned();
    expect_err(
        crate::scanner::ingest_media(serde_json::to_string(&vec![blank_id]).unwrap()),
        "invalid_settings",
    );

    // Невалидные батчи ничего не добавили в индекс.
    let stats = parse_value(&crate::scanner::index_stats().unwrap());
    assert_eq!(
        stats,
        json!({"count": 0, "photos": 0, "videos": 0, "total_bytes": 0})
    );

    expect_err(
        crate::scanner::query_selection("{bad".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::scanner::query_selection("[]".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::scanner::query_selection(json!({"kinds": ["audio"]}).to_string()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// features: счётчики, политики, strip_gps/strip_metadata, видео
// ---------------------------------------------------------------------------

#[test]
fn features_summary_counts_blocks_and_preserves() {
    let p1 = with_features(
        media_item("p1", MediaKind::Photo, "p1.jpg", "jpg", 1_000_000),
        &[FeatureId::MotionPhoto, FeatureId::UltraHdrGainmap],
    );
    let p2 = with_features(
        media_item("p2", MediaKind::Photo, "p2.jpg", "jpg", 1_000_000),
        &[FeatureId::UltraHdrGainmap],
    );
    let p3 = media_item("p3", MediaKind::Photo, "p3.jpg", "jpg", 1_000_000);
    let v1 = with_features(
        media_item("v1", MediaKind::Video, "v1.mp4", "mp4", 5_000_000),
        &[FeatureId::Hdr10],
    );
    let items = vec![p1, p2, p3, v1];

    // AVIF: MotionPhoto и UltraHdr несовместимы (G5.3: Preserve блокирует).
    let avif = OutputProfile::Photo {
        codec: PhotoCodec::Avif,
    };
    let request = json!({
        "items": items_json(&items),
        "output": serde_json::to_value(avif).unwrap(),
        "policies": serde_json::to_value(BTreeMap::<FeatureId, FeaturePolicy>::new()).unwrap(),
    })
    .to_string();
    let plan: FeaturePlan =
        serde_json::from_str(&crate::features::feature_summary(request).unwrap()).unwrap();
    assert_eq!(plan.output, avif);
    assert_eq!(plan.total_files, 3);
    assert!(!plan.allowed);
    assert_eq!(
        plan.blocked_file_ids,
        vec!["p1".to_owned(), "p2".to_owned()]
    );
    assert_eq!(
        plan.blocked_features,
        vec![FeatureId::MotionPhoto, FeatureId::UltraHdrGainmap]
    );
    assert!(!plan.reasons.is_empty());
    assert_eq!(plan.entries.len(), 8);
    assert!(!plan.entries.iter().any(|e| e.feature == FeatureId::Hdr10));

    let motion = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::MotionPhoto)
        .unwrap();
    assert_eq!(motion.present_count, 1);
    assert_eq!(motion.total_count, 3);
    assert_eq!(motion.affected_file_ids, vec!["p1".to_owned()]);
    assert_eq!(motion.compat, FeatureCompat::Incompatible);
    assert_eq!(motion.policy, FeaturePolicy::Preserve);
    assert_eq!(motion.outcome, FeatureOutcome::Blocked);
    assert!(motion.available);
    assert!(!motion.title.is_empty());

    let ultra = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::UltraHdrGainmap)
        .unwrap();
    assert_eq!(ultra.present_count, 2);
    assert_eq!(ultra.total_count, 3);
    assert_eq!(
        ultra.affected_file_ids,
        vec!["p1".to_owned(), "p2".to_owned()]
    );
    assert_eq!(ultra.compat, FeatureCompat::Incompatible);
    assert_eq!(ultra.policy, FeaturePolicy::Preserve);
    assert_eq!(ultra.outcome, FeatureOutcome::Blocked);
    assert!(ultra.available);

    let gps = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::GpsLocation)
        .unwrap();
    assert_eq!(gps.present_count, 0);
    assert_eq!(gps.total_count, 3);
    assert!(!gps.available);
    assert_eq!(gps.outcome, FeatureOutcome::NotPresent);
    assert!(gps.affected_file_ids.is_empty());

    // Явный Remove для MotionPhoto снимает только его блокировку; UltraHdr всё ещё блокирует.
    let remove_motion_request = json!({
        "items": items_json(&items),
        "output": serde_json::to_value(avif).unwrap(),
        "policies": {"motion_photo": "remove"},
    })
    .to_string();
    let motion_only: FeaturePlan =
        serde_json::from_str(&crate::features::feature_summary(remove_motion_request).unwrap())
            .unwrap();
    assert!(!motion_only.allowed);
    assert_eq!(
        motion_only.blocked_features,
        vec![FeatureId::UltraHdrGainmap]
    );

    // Remove обоих дополнений разрешает AVIF.
    let remove_request = json!({
        "items": items_json(&items),
        "output": serde_json::to_value(avif).unwrap(),
        "policies": {"motion_photo": "remove", "ultra_hdr_gainmap": "remove"},
    })
    .to_string();
    let removed: FeaturePlan =
        serde_json::from_str(&crate::features::feature_summary(remove_request).unwrap()).unwrap();
    assert!(removed.allowed);
    assert!(removed.blocked_file_ids.is_empty());
    assert!(removed.blocked_features.is_empty());
    let motion_removed = removed
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::MotionPhoto)
        .unwrap();
    assert_eq!(motion_removed.present_count, 1);
    assert_eq!(motion_removed.policy, FeaturePolicy::Remove);
    assert_eq!(motion_removed.outcome, FeatureOutcome::Removed);
    assert_eq!(motion_removed.compat, FeatureCompat::Incompatible);

    // JPEG: оба дополнения Convertible и Preserve → разрешено.
    let jpeg = OutputProfile::Photo {
        codec: PhotoCodec::Jpeg,
    };
    let jpeg_request = json!({
        "items": items_json(&items),
        "output": serde_json::to_value(jpeg).unwrap(),
    })
    .to_string();
    let jpeg_plan: FeaturePlan =
        serde_json::from_str(&crate::features::feature_summary(jpeg_request).unwrap()).unwrap();
    assert!(jpeg_plan.allowed);
    assert!(jpeg_plan.blocked_file_ids.is_empty());
    assert!(jpeg_plan.blocked_features.is_empty());
    let motion_jpeg = jpeg_plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::MotionPhoto)
        .unwrap();
    assert_eq!(motion_jpeg.compat, FeatureCompat::Convertible);
    assert_eq!(motion_jpeg.outcome, FeatureOutcome::Preserved);
    let ultra_jpeg = jpeg_plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::UltraHdrGainmap)
        .unwrap();
    assert_eq!(ultra_jpeg.compat, FeatureCompat::Convertible);
    assert_eq!(ultra_jpeg.outcome, FeatureOutcome::Preserved);

    expect_err(
        crate::features::feature_summary("{bad".to_owned()),
        "invalid_settings",
    );
}

#[test]
fn features_resolve_photo_strip_gps_and_metadata() {
    let p1 = with_features(
        media_item("p1", MediaKind::Photo, "p1.jpg", "jpg", 1_000_000),
        &[
            FeatureId::GpsLocation,
            FeatureId::ExifXmp,
            FeatureId::IccProfile,
        ],
    );
    let items = vec![p1];

    // strip_gps=true → удаляется только GPS.
    let gps_settings = PhotoSettings {
        codec: PhotoCodec::Jxl,
        strip_gps: true,
        ..PhotoSettings::default()
    };
    let request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&gps_settings).unwrap(),
    })
    .to_string();
    let plan: FeaturePlan =
        serde_json::from_str(&crate::features::resolve_photo_features(request).unwrap()).unwrap();
    assert!(plan.allowed);
    assert_eq!(plan.total_files, 1);
    assert_eq!(
        plan.output,
        OutputProfile::Photo {
            codec: PhotoCodec::Jxl
        }
    );

    let gps = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::GpsLocation)
        .unwrap();
    assert_eq!(gps.present_count, 1);
    assert!(gps.available);
    assert_eq!(gps.policy, FeaturePolicy::Remove);
    assert_eq!(gps.outcome, FeatureOutcome::Removed);
    assert_eq!(gps.compat, FeatureCompat::Convertible);

    for feature in [FeatureId::ExifXmp, FeatureId::IccProfile] {
        let entry = plan.entries.iter().find(|e| e.feature == feature).unwrap();
        assert_eq!(entry.policy, FeaturePolicy::Preserve, "feature {feature:?}");
        assert_eq!(
            entry.outcome,
            FeatureOutcome::Preserved,
            "feature {feature:?}"
        );
    }

    // strip_metadata=true → удаляются ICC, EXIF/XMP, GPS.
    let metadata_settings = PhotoSettings {
        codec: PhotoCodec::Jxl,
        strip_metadata: true,
        ..PhotoSettings::default()
    };
    let metadata_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&metadata_settings).unwrap(),
    })
    .to_string();
    let metadata_plan: FeaturePlan =
        serde_json::from_str(&crate::features::resolve_photo_features(metadata_request).unwrap())
            .unwrap();
    assert!(metadata_plan.allowed);
    for feature in [
        FeatureId::GpsLocation,
        FeatureId::ExifXmp,
        FeatureId::IccProfile,
    ] {
        let entry = metadata_plan
            .entries
            .iter()
            .find(|e| e.feature == feature)
            .unwrap();
        assert_eq!(entry.policy, FeaturePolicy::Remove, "feature {feature:?}");
        assert_eq!(
            entry.outcome,
            FeatureOutcome::Removed,
            "feature {feature:?}"
        );
    }

    // Невалидные настройки и битый JSON.
    let bad_settings = PhotoSettings {
        quality: 0,
        ..PhotoSettings::default()
    };
    let bad_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&bad_settings).unwrap(),
    })
    .to_string();
    expect_err(
        crate::features::resolve_photo_features(bad_request),
        "invalid_settings",
    );
    expect_err(
        crate::features::resolve_photo_features("{".to_owned()),
        "invalid_settings",
    );
}

#[test]
fn features_resolve_video_base_and_incompatible() {
    let v1 = with_features(
        media_item("v1", MediaKind::Video, "v1.mp4", "mp4", 50_000_000),
        &[FeatureId::Hdr10, FeatureId::Spherical360],
    );
    let p1 = media_item("p1", MediaKind::Photo, "p1.jpg", "jpg", 1_000);
    let items = vec![v1, p1];

    // Базовый вызов: 10-бит, MP4, SVT-AV1, Copy → оба дополнения Preserved.
    let request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(VideoSettings::default()).unwrap(),
    })
    .to_string();
    let plan: FeaturePlan =
        serde_json::from_str(&crate::features::resolve_video_features(request).unwrap()).unwrap();
    assert!(plan.allowed);
    assert_eq!(plan.total_files, 1);
    assert_eq!(plan.entries.len(), 11);
    assert!(plan.blocked_file_ids.is_empty());

    let hdr = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::Hdr10)
        .unwrap();
    assert_eq!(hdr.present_count, 1);
    assert_eq!(hdr.total_count, 1);
    assert_eq!(hdr.compat, FeatureCompat::Convertible);
    assert_eq!(hdr.outcome, FeatureOutcome::Preserved);
    assert!(hdr.available);

    let spherical = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::Spherical360)
        .unwrap();
    assert_eq!(spherical.present_count, 1);
    assert_eq!(spherical.compat, FeatureCompat::Convertible);
    assert_eq!(spherical.outcome, FeatureOutcome::Preserved);
    assert!(spherical.available);

    let hdr_plus = plan
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::Hdr10Plus)
        .unwrap();
    assert_eq!(hdr_plus.present_count, 0);
    assert!(!hdr_plus.available);
    assert_eq!(hdr_plus.outcome, FeatureOutcome::NotPresent);

    // 8-бит делает HDR10 несовместимым → блокировка при Preserve.
    let eight_bit = VideoSettings {
        bit_depth: BitDepth::Eight,
        ..VideoSettings::default()
    };
    let blocked_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&eight_bit).unwrap(),
    })
    .to_string();
    let blocked: FeaturePlan =
        serde_json::from_str(&crate::features::resolve_video_features(blocked_request).unwrap())
            .unwrap();
    assert!(!blocked.allowed);
    assert_eq!(blocked.blocked_file_ids, vec!["v1".to_owned()]);
    assert_eq!(blocked.blocked_features, vec![FeatureId::Hdr10]);
    let blocked_hdr = blocked
        .entries
        .iter()
        .find(|e| e.feature == FeatureId::Hdr10)
        .unwrap();
    assert_eq!(blocked_hdr.compat, FeatureCompat::Incompatible);
    assert_eq!(blocked_hdr.outcome, FeatureOutcome::Blocked);

    // Невалидные настройки и битый JSON.
    let bad_settings = VideoSettings {
        rate: VideoRate::Crf { crf: 64 },
        ..VideoSettings::default()
    };
    let bad_request = json!({
        "items": items_json(&items),
        "settings": serde_json::to_value(&bad_settings).unwrap(),
    })
    .to_string();
    expect_err(
        crate::features::resolve_video_features(bad_request),
        "invalid_settings",
    );
    expect_err(
        crate::features::resolve_video_features("{".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::features::resolve_video_features("null".to_owned()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// layout: MirrorSource, пути, дерево, ошибки расширений
// ---------------------------------------------------------------------------

#[test]
fn layout_plan_mirror_source_paths_and_tree() {
    let mut p1 = media_item("p1", MediaKind::Photo, "photo.jpg", "jpg", 1_000);
    p1.folder = "Pictures/1".to_owned();
    p1.bucket = "1".to_owned();
    p1.root_folder = None;

    let mut p2 = media_item("p2", MediaKind::Photo, "nested.png", "png", 2_000);
    p2.folder = "Pictures/1/2024".to_owned();
    p2.bucket = "1".to_owned();
    p2.root_folder = Some("Pictures".to_owned());

    let mut v1 = media_item("v1", MediaKind::Video, "clip.mp4", "mp4", 5_000);
    v1.folder = "DCIM/Camera".to_owned();
    v1.bucket = "Camera".to_owned();
    v1.root_folder = None;

    let request = LayoutRequest {
        items: vec![p1, p2, v1],
        layout: OutputLayoutConfig::MirrorSource,
        photo_extension: "avif".to_owned(),
        video_extension: "mp4".to_owned(),
        existing_paths: Vec::new(),
    };
    let request_value = serde_json::to_value(&request).unwrap();
    assert_eq!(request_value["layout"], json!({"policy": "mirror_source"}));

    let plan: LayoutPlan =
        serde_json::from_str(&crate::layout::plan_layout(request_value.to_string()).unwrap())
            .unwrap();
    assert_eq!(plan.entries.len(), 3);

    // p1 без выбранного корня → bucket "1".
    assert_eq!(plan.entries[0].media_id, "p1");
    assert_eq!(plan.entries[0].kind, MediaKind::Photo);
    assert_eq!(plan.entries[0].relative_path, "1/photo.avif");
    assert_eq!(plan.entries[0].file_name, "photo.avif");
    assert_eq!(plan.entries[0].target_folder, "1");
    assert_eq!(plan.entries[0].source_folder, "Pictures/1");

    // p2 с корнем Pictures → вложенная папка 1/2024.
    assert_eq!(plan.entries[1].media_id, "p2");
    assert_eq!(plan.entries[1].relative_path, "1/2024/nested.avif");
    assert_eq!(plan.entries[1].file_name, "nested.avif");
    assert_eq!(plan.entries[1].target_folder, "1/2024");
    assert_eq!(plan.entries[1].source_folder, "Pictures/1/2024");

    // v1 без корня → bucket "Camera".
    assert_eq!(plan.entries[2].media_id, "v1");
    assert_eq!(plan.entries[2].kind, MediaKind::Video);
    assert_eq!(plan.entries[2].relative_path, "Camera/clip.mp4");
    assert_eq!(plan.entries[2].file_name, "clip.mp4");
    assert_eq!(plan.entries[2].target_folder, "Camera");
    assert_eq!(plan.entries[2].source_folder, "DCIM/Camera");

    // Дерево папок в отсортированном порядке с глубиной и статистикой.
    let folders: Vec<(&str, usize, usize, u64)> = plan
        .folders
        .iter()
        .map(|f| (f.path.as_str(), f.depth, f.file_count, f.source_bytes))
        .collect();
    assert_eq!(
        folders,
        vec![
            ("1", 1, 1, 1_000),
            ("1/2024", 2, 1, 2_000),
            ("Camera", 1, 1, 5_000),
        ]
    );

    assert_eq!(
        plan.mkdir_sequences,
        vec![
            vec!["1".to_owned()],
            vec!["1".to_owned(), "2024".to_owned()],
            vec!["Camera".to_owned()],
        ]
    );

    // Пустые расширения → invalid_settings.
    let empty_photo = LayoutRequest {
        photo_extension: String::new(),
        ..request.clone()
    };
    expect_err(
        crate::layout::plan_layout(serde_json::to_string(&empty_photo).unwrap()),
        "invalid_settings",
    );
    let mut empty_video = request.clone();
    empty_video.video_extension = "   ".to_owned();
    expect_err(
        crate::layout::plan_layout(serde_json::to_string(&empty_video).unwrap()),
        "invalid_settings",
    );
    expect_err(
        crate::layout::plan_layout("{bad".to_owned()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// soc: профили, detect, thread_plan
// ---------------------------------------------------------------------------

fn soc_info(model: &str, hardware: &str, board: &str, freqs: Vec<u32>) -> SocInfo {
    SocInfo {
        soc_model: model.to_owned(),
        hardware: hardware.to_owned(),
        board: board.to_owned(),
        manufacturer: "Qualcomm".to_owned(),
        logical_cores: u32::try_from(freqs.len().max(8)).unwrap(),
        max_freq_khz: freqs,
        capacities: Vec::new(),
    }
}

#[test]
fn soc_resolve_and_detect_profiles() {
    let elite = soc_info(
        "SM8750",
        "qcom",
        "sun",
        vec![
            3_530_000, 3_530_000, 3_530_000, 3_530_000, 3_530_000, 3_530_000, 4_320_000, 4_320_000,
        ],
    );
    let elite_json = serde_json::to_string(&elite).unwrap();
    let resolution = parse_value(&crate::soc::resolve_soc_profile(elite_json.clone()).unwrap());
    assert_eq!(resolution["info"]["soc_model"], "SM8750");
    assert_eq!(resolution["profile"], "snapdragon8_elite");
    assert_eq!(resolution["tuning"]["profile"], "snapdragon8_elite");
    assert_eq!(resolution["tuning"]["max_photo_workers"], 6);
    assert_eq!(resolution["tuning"]["recommended_power_mode"], "fast");
    assert_eq!(resolution["tuning"]["is_big_little"], false);
    assert_eq!(resolution["thread_plan"]["profile"], "snapdragon8_elite");
    assert_eq!(resolution["thread_plan"]["logical_cores"], 8);
    let levels = resolution["thread_plan"]["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 5);
    let threads: Vec<u64> = levels
        .iter()
        .map(|l| l["threads"].as_u64().unwrap())
        .collect();
    assert_eq!(threads, vec![1, 2, 4, 6, 8]);
    let modes: Vec<&str> = levels.iter().map(|l| l["mode"].as_str().unwrap()).collect();
    assert_eq!(
        modes,
        vec!["economy", "light", "balanced", "fast", "maximum"]
    );
    assert_eq!(levels[4]["photo_cores"].as_array().unwrap().len(), 8);
    assert_eq!(levels[4]["video_cores"].as_array().unwrap().len(), 8);
    let detected: String =
        serde_json::from_str(&crate::soc::detect_soc_profile(elite_json).unwrap()).unwrap();
    assert_eq!(detected, "snapdragon8_elite");

    let gen3 = soc_info(
        "SM8650",
        "qcom",
        "pineapple",
        vec![
            2_270_000, 2_270_000, 2_960_000, 2_960_000, 3_150_000, 3_150_000, 3_150_000, 3_300_000,
        ],
    );
    let gen3_json = serde_json::to_string(&gen3).unwrap();
    let resolution = parse_value(&crate::soc::resolve_soc_profile(gen3_json.clone()).unwrap());
    assert_eq!(resolution["profile"], "snapdragon8_gen3");
    assert_eq!(resolution["tuning"]["max_photo_workers"], 4);
    assert_eq!(resolution["tuning"]["recommended_power_mode"], "balanced");
    assert_eq!(resolution["tuning"]["is_big_little"], true);
    assert_eq!(resolution["thread_plan"]["profile"], "snapdragon8_gen3");
    let levels = resolution["thread_plan"]["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 5);
    let threads: Vec<u64> = levels
        .iter()
        .map(|l| l["threads"].as_u64().unwrap())
        .collect();
    assert_eq!(threads, vec![1, 2, 4, 6, 8]);
    let detected: String =
        serde_json::from_str(&crate::soc::detect_soc_profile(gen3_json).unwrap()).unwrap();
    assert_eq!(detected, "snapdragon8_gen3");

    let unknown = soc_info("unknown", "unknown", "unknown", Vec::new());
    let unknown_json = serde_json::to_string(&unknown).unwrap();
    let resolution = parse_value(&crate::soc::resolve_soc_profile(unknown_json.clone()).unwrap());
    assert_eq!(resolution["profile"], "generic");
    assert_eq!(resolution["tuning"]["max_photo_workers"], 4);
    assert_eq!(resolution["tuning"]["recommended_power_mode"], "balanced");
    assert_eq!(resolution["tuning"]["is_big_little"], false);
    let levels = resolution["thread_plan"]["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 5);
    let detected: String =
        serde_json::from_str(&crate::soc::detect_soc_profile(unknown_json).unwrap()).unwrap();
    assert_eq!(detected, "generic");

    // Подстрока "sun" в "sunny" не должна давать Elite (токен, не подстрока).
    let sunny = soc_info("x", "qcom", "sunny", Vec::new());
    let detected: String = serde_json::from_str(
        &crate::soc::detect_soc_profile(serde_json::to_string(&sunny).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(detected, "generic");

    expect_err(
        crate::soc::resolve_soc_profile("{bad".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::soc::detect_soc_profile("not-json".to_owned()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// flow: примеры из плана
// ---------------------------------------------------------------------------

fn base_flow_input() -> PhotoFlowInput {
    PhotoFlowInput {
        smart_enabled: true,
        power_mode: PowerMode::Balanced,
        logical_cores: 8,
        available_ram_bytes: Some(8 * 1024 * 1024 * 1024),
        current_temp_tenths: Some(350),
        thermal_policy: ThermalPolicy {
            enabled: true,
            stop_celsius: 45,
            resume_override_enabled: false,
            resume_celsius: 42,
        },
        thermal_paused: false,
        soc_profile: SocProfile::Generic,
        queued_photos: 6,
        worker_cost: PhotoWorkerCost {
            bytes_per_pixel: 8.0,
            fixed_bytes: 64 * 1024 * 1024,
            pixels: 12_000_000,
        },
    }
}

fn flow_decision(input: &PhotoFlowInput) -> PhotoFlowDecision {
    let output = crate::flow::compute_photo_flow(serde_json::to_string(input).unwrap()).unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn flow_compute_photo_flow_examples() {
    let base = base_flow_input();

    // 8 ядер, Balanced (4 потока), RAM достаточно, 35 °C, Generic, очередь 6 → 4 воркера.
    let decision = flow_decision(&base);
    assert!(decision.smart_enabled);
    assert_eq!(decision.workers, 4);
    assert_eq!(decision.threads_per_worker, 1);
    assert_eq!(decision.cpu_limit, 4);
    assert!(decision.ram_limit >= 4);
    assert_eq!(decision.temp_limit, 4);
    assert_eq!(decision.soc_limit, 4);
    assert_eq!(decision.queue_limit, 6);
    assert_eq!(decision.limiting_factor, FlowLimit::Cpu);
    assert!(!decision.ram_insufficient);
    assert!(!decision.temp_unavailable);
    assert!(!decision.thermal_paused);
    assert!(decision.threads_per_worker * decision.workers <= decision.cpu_limit);

    // 44 °C → 2 воркера.
    let mut hot = base.clone();
    hot.current_temp_tenths = Some(440);
    let decision = flow_decision(&hot);
    assert_eq!(decision.cpu_limit, 4);
    assert_eq!(decision.temp_limit, 2);
    assert_eq!(decision.workers, 2);
    assert_eq!(decision.threads_per_worker, 2);
    assert_eq!(decision.limiting_factor, FlowLimit::Temperature);

    // Граница 44.9 °C → 1 воркер.
    hot.current_temp_tenths = Some(449);
    let decision = flow_decision(&hot);
    assert_eq!(decision.temp_limit, 1);
    assert_eq!(decision.workers, 1);
    assert_eq!(decision.limiting_factor, FlowLimit::Temperature);

    // thermal_paused=true → 0 воркеров.
    let mut paused = base.clone();
    paused.thermal_paused = true;
    let decision = flow_decision(&paused);
    assert_eq!(decision.workers, 0);
    assert!(decision.thermal_paused);
    assert_eq!(decision.limiting_factor, FlowLimit::ThermalPause);
    assert_eq!(decision.threads_per_worker, 4);

    // smart_enabled=false → 1 воркер, 4 потока на воркер.
    let mut no_smart = base.clone();
    no_smart.smart_enabled = false;
    let decision = flow_decision(&no_smart);
    assert!(!decision.smart_enabled);
    assert_eq!(decision.workers, 1);
    assert_eq!(decision.threads_per_worker, 4);
    assert_eq!(decision.limiting_factor, FlowLimit::SmartOff);
    assert!(decision.reason.contains("выключен"));

    // Пустая очередь → 0 воркеров.
    let mut empty_queue = base.clone();
    empty_queue.queued_photos = 0;
    let decision = flow_decision(&empty_queue);
    assert_eq!(decision.workers, 0);
    assert_eq!(decision.limiting_factor, FlowLimit::EmptyQueue);

    // Неизвестная температура → ограничения нет, флаг temp_unavailable.
    let mut no_temp = base.clone();
    no_temp.current_temp_tenths = None;
    let decision = flow_decision(&no_temp);
    assert!(decision.temp_unavailable);
    assert_eq!(decision.temp_limit, decision.cpu_limit);
    assert_eq!(decision.workers, 4);

    // logical_cores=0 → invalid_settings.
    let mut zero_cores = base.clone();
    zero_cores.logical_cores = 0;
    expect_err(
        crate::flow::compute_photo_flow(serde_json::to_string(&zero_cores).unwrap()),
        "invalid_settings",
    );

    // Невалидная температурная политика внутри входа → invalid_settings.
    let mut bad_policy = base.clone();
    bad_policy.thermal_policy.resume_override_enabled = true;
    bad_policy.thermal_policy.resume_celsius = 45;
    expect_err(
        crate::flow::compute_photo_flow(serde_json::to_string(&bad_policy).unwrap()),
        "invalid_settings",
    );
    expect_err(
        crate::flow::compute_photo_flow("{bad".to_owned()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// convert: только чистые ошибки без запуска FFmpeg
// ---------------------------------------------------------------------------

#[test]
fn convert_photo_and_video_error_paths() {
    // HEIC → unsupported (через Rust-структуру).
    let heic = PhotoSettings {
        codec: PhotoCodec::Heic,
        ..PhotoSettings::default()
    };
    let heic_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": "in.jpg",
        "output_path": "out.heic",
        "settings": serde_json::to_value(&heic).unwrap(),
    })
    .to_string();
    expect_err(crate::convert::convert_photo(heic_request), "unsupported");

    // Контрактное serde-имя "heic" в сыром JSON.
    let raw_heic = r#"{"ffmpeg_path":"/nonexistent/ffmpeg-shrink-test","input_path":"in.jpg","output_path":"out.heic","settings":{"codec":"heic"}}"#;
    expect_err(
        crate::convert::convert_photo(raw_heic.to_owned()),
        "unsupported",
    );

    // quality=0 → invalid_settings (валидация до запуска процесса).
    let bad_quality = PhotoSettings {
        quality: 0,
        ..PhotoSettings::default()
    };
    let bad_quality_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": "in.jpg",
        "output_path": "out.jpg",
        "settings": serde_json::to_value(&bad_quality).unwrap(),
    })
    .to_string();
    expect_err(
        crate::convert::convert_photo(bad_quality_request),
        "invalid_settings",
    );

    // Валидные PNG-настройки + существующий вход, но несуществующий ffmpeg →
    // ImageError::Exec → "engine" (probe дополнений не падает на отсутствии файла).
    let existing_input = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let png = PhotoSettings {
        codec: PhotoCodec::Png,
        ..PhotoSettings::default()
    };
    let png_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": existing_input,
        "output_path": "out.png",
        "settings": serde_json::to_value(&png).unwrap(),
        "threads": 2,
    })
    .to_string();
    let error = expect_err(crate::convert::convert_photo(png_request), "engine");
    assert!(!error.message().is_empty());

    // Валидные JPEG-настройки (threads по умолчанию) → тоже "engine".
    let jpeg = PhotoSettings {
        codec: PhotoCodec::Jpeg,
        ..PhotoSettings::default()
    };
    let jpeg_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": existing_input,
        "output_path": "out.jpg",
        "settings": serde_json::to_value(&jpeg).unwrap(),
    })
    .to_string();
    expect_err(crate::convert::convert_photo(jpeg_request), "engine");

    // Реально отсутствующий вход → io (probe дополнений читает вход до FFmpeg).
    let missing_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": "in-missing-shrink.jpg",
        "output_path": "out.png",
        "settings": serde_json::to_value(&png).unwrap(),
    })
    .to_string();
    expect_err(crate::convert::convert_photo(missing_request), "io");

    // Битый JSON фото.
    expect_err(
        crate::convert::convert_photo("{bad".to_owned()),
        "invalid_settings",
    );

    // Видео: невалидные настройки → invalid_settings (без запуска FFmpeg).
    let bad_video = VideoSettings {
        rate: VideoRate::Crf { crf: 64 },
        ..VideoSettings::default()
    };
    let bad_video_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": "in.mp4",
        "output_path": "out.mp4",
        "settings": serde_json::to_value(&bad_video).unwrap(),
    })
    .to_string();
    expect_err(
        crate::convert::convert_video(bad_video_request),
        "invalid_settings",
    );

    // WebM + AAC несовместимы по аудио.
    let bad_webm = VideoSettings {
        container: Container::Webm,
        audio: AudioSettings {
            codec: AudioCodec::Aac,
            bitrate_kbps: 128,
        },
        ..VideoSettings::default()
    };
    let bad_webm_request = json!({
        "ffmpeg_path": "/nonexistent/ffmpeg-shrink-test",
        "input_path": "in.mp4",
        "output_path": "out.webm",
        "settings": serde_json::to_value(&bad_webm).unwrap(),
    })
    .to_string();
    expect_err(
        crate::convert::convert_video(bad_webm_request),
        "invalid_settings",
    );

    expect_err(
        crate::convert::convert_video("not-json".to_owned()),
        "invalid_settings",
    );
}

// ---------------------------------------------------------------------------
// events: overall_percent
// ---------------------------------------------------------------------------

#[test]
fn events_overall_percent_rounding_and_finalization() {
    let zero = shrink_pipeline::JobCounts::default();
    assert_close(
        f64::from(crate::events::overall_percent(&zero, 0.0, false)),
        0.0,
    );
    assert_close(
        f64::from(crate::events::overall_percent(&zero, 5.0, true)),
        0.0,
    );

    // 1 завершён + 1 из 2 pending → (1+1)/3*100 = 66.67 → floor 66 до финализации.
    let counts = shrink_pipeline::JobCounts {
        total: 3,
        succeeded: 1,
        pending: 2,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&counts, 1.0, false)),
        66.0,
    );
    assert_close(
        f64::from(crate::events::overall_percent(&counts, 1.0, true)),
        200.0 / 3.0,
    );

    // Все завершены: до финализации 99, после — 100.
    let full = shrink_pipeline::JobCounts {
        total: 1,
        succeeded: 1,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&full, 0.0, false)),
        99.0,
    );
    assert_close(
        f64::from(crate::events::overall_percent(&full, 0.0, true)),
        100.0,
    );

    // Суммарный прогресс активных ограничен числом pending.
    let pending_only = shrink_pipeline::JobCounts {
        total: 1,
        pending: 1,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&pending_only, 5.0, false)),
        99.0,
    );

    // Терминальные состояния (failed/cancelled) считаются завершёнными.
    let mixed = shrink_pipeline::JobCounts {
        total: 2,
        failed: 1,
        pending: 1,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&mixed, 0.5, false)),
        75.0,
    );

    let in_progress = shrink_pipeline::JobCounts {
        total: 2,
        pending: 2,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&in_progress, 0.25, false)),
        12.0,
    );
    assert_close(
        f64::from(crate::events::overall_percent(&in_progress, 0.25, true)),
        12.5,
    );

    let cancelled = shrink_pipeline::JobCounts {
        total: 2,
        cancelled: 2,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&cancelled, 0.0, false)),
        99.0,
    );
    assert_close(
        f64::from(crate::events::overall_percent(&cancelled, 0.0, true)),
        100.0,
    );
}

// ---------------------------------------------------------------------------
// control: задания, паузы, температуры, мощность, события
// ---------------------------------------------------------------------------

struct RecordingListener {
    events: Mutex<Vec<Value>>,
}

impl RecordingListener {
    fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
        }
    }

    fn drain(&self) -> Vec<Value> {
        let mut guard = self.events.lock().unwrap();
        std::mem::take(&mut *guard)
    }
}

impl crate::events::ProgressListener for RecordingListener {
    fn on_event(&self, event_json: String) {
        let parsed: Value = serde_json::from_str(&event_json).unwrap();
        self.events.lock().unwrap().push(parsed);
    }
}

fn lock_control() -> MutexGuard<'static, ()> {
    let guard = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::control::reset_for_tests();
    guard
}

fn register_listener() -> Arc<RecordingListener> {
    let listener = Arc::new(RecordingListener::new());
    let trait_listener: Arc<dyn crate::events::ProgressListener> = listener.clone();
    let response = crate::control::set_progress_listener(trait_listener).unwrap();
    let value = parse_value(&response);
    assert_eq!(value["registered"], true);
    listener
}

fn control_flow_input() -> PhotoFlowInput {
    PhotoFlowInput {
        smart_enabled: true,
        power_mode: PowerMode::Balanced,
        logical_cores: 8,
        available_ram_bytes: Some(8 * 1024 * 1024 * 1024),
        current_temp_tenths: Some(350),
        thermal_policy: ThermalPolicy::default(),
        thermal_paused: false,
        soc_profile: SocProfile::Generic,
        queued_photos: 2,
        worker_cost: PhotoWorkerCost {
            bytes_per_pixel: 8.0,
            fixed_bytes: 64 * 1024 * 1024,
            pixels: 12_000_000,
        },
    }
}

fn job_item_value(media: &MediaItem, relative_output_path: &str) -> Value {
    json!({
        "media": serde_json::to_value(media).unwrap(),
        "relative_output_path": relative_output_path,
    })
}

fn job_request_value(job_id: &str, items: Vec<Value>, flow: Option<Value>) -> Value {
    let mut value = json!({
        "job_id": job_id,
        "created_at_ms": 1,
        "output_root": "/tmp/out",
        "items": items,
        "run_policy": serde_json::to_value(RunPolicy::default()).unwrap(),
    });
    if let Some(flow) = flow {
        value["photo_flow_input"] = flow;
    }
    value
}

fn two_item_job_request(job_id: &str, flow: Option<Value>) -> Value {
    let photo = media_item("p1", MediaKind::Photo, "a.jpg", "jpg", 1_000_000);
    let video = media_item("v2", MediaKind::Video, "b.mp4", "mp4", 5_000_000);
    job_request_value(
        job_id,
        vec![
            job_item_value(&photo, "1/a.jpg"),
            job_item_value(&video, "2/b.mp4"),
        ],
        flow,
    )
}

fn single_item_job_request(job_id: &str, flow: Option<Value>) -> Value {
    let photo = media_item("p1", MediaKind::Photo, "a.jpg", "jpg", 1_000_000);
    job_request_value(job_id, vec![job_item_value(&photo, "1/a.jpg")], flow)
}

fn event_value(events: &[Value], index: usize) -> &Value {
    events
        .get(index)
        .unwrap_or_else(|| panic!("нет события с индексом {index}: {events:?}"))
}

#[test]
fn control_start_job_creates_manifest_and_emits_event() {
    let _guard = lock_control();
    let listener = register_listener();

    let request = two_item_job_request(
        "j1",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let response = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(response["job_id"], "j1");
    assert_eq!(response["changed"], true);
    assert_eq!(response["manifest"]["schema_version"], 1);
    assert_eq!(response["manifest"]["job_id"], "j1");
    assert_eq!(response["manifest"]["created_at_ms"], 1);
    assert_eq!(response["manifest"]["state"], "running");
    assert_eq!(response["manifest"]["output_root"], "/tmp/out");
    assert_eq!(response["manifest"]["user_paused"], false);
    assert_eq!(response["manifest"]["thermal_hold"], false);
    assert_eq!(response["manifest"]["items"].as_array().unwrap().len(), 2);
    assert_eq!(response["flow_decision"]["workers"], 2);
    assert_eq!(response["flow_decision"]["smart_enabled"], true);
    assert_eq!(
        response["flow_decision"]["workers"].as_u64().unwrap() > 0,
        true
    );

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    for key in [
        "overall_percent",
        "flow_decision",
        "active_workers",
        "parallel_workers",
        "pause_reason",
        "thermal_temp_c",
        "resumed",
        "job_state",
    ] {
        assert!(
            event.get(key).is_some(),
            "в событии нет ключа {key}: {event}"
        );
    }
    assert_eq!(event["job_id"], "j1");
    assert_eq!(event["job_state"], "running");
    assert_eq!(event["resumed"], false);
    assert!(event["pause_reason"].is_null());
    assert!(event["thermal_temp_c"].is_null());
    assert_eq!(event["active_workers"], 0);
    assert_eq!(event["parallel_workers"], 2);
    assert_eq!(event["flow_decision"]["workers"], 2);
    assert_eq!(event["counts"]["total"], 2);
    assert_eq!(event["counts"]["pending"], 2);
    assert_close(event["overall_percent"].as_f64().unwrap(), 0.0);
    assert_eq!(event["message"], "Задание зарегистрировано");

    let manifest_output = crate::control::job_manifest("j1".to_owned()).unwrap();
    let manifest: JobManifest = serde_json::from_str(&manifest_output).unwrap();
    assert_eq!(manifest.job_id, "j1");
    assert_eq!(manifest.created_at_ms, 1);
    assert_eq!(manifest.state, JobState::Running);
    assert_eq!(manifest.output_root, "/tmp/out");
    assert_eq!(manifest.items.len(), 2);
    assert_eq!(manifest.items[0].media.id, "p1");
    assert_eq!(manifest.items[0].relative_output_path, "1/a.jpg");
    assert_eq!(manifest.items[0].state, ItemState::Pending);
    assert_eq!(manifest.items[1].media.id, "v2");
    assert_eq!(manifest.items[1].relative_output_path, "2/b.mp4");
    assert_eq!(manifest.items[1].state, ItemState::Pending);
}

#[test]
fn control_start_job_validation_errors() {
    let _guard = lock_control();
    let listener = register_listener();

    let photo = media_item("p1", MediaKind::Photo, "a.jpg", "jpg", 1_000);

    // Базовое успешное задание для проверки дубликата id.
    let ok_request = single_item_job_request("dup", None);
    let ok_response = parse_value(&crate::control::start_job(ok_request.to_string()).unwrap());
    assert_eq!(ok_response["changed"], true);
    let _ = listener.drain();

    // Дубликат job_id.
    expect_err(
        crate::control::start_job(ok_request.to_string()),
        "invalid_settings",
    );

    // Пустой список items.
    let empty_items = job_request_value("empty", Vec::new(), None);
    expect_err(
        crate::control::start_job(empty_items.to_string()),
        "invalid_settings",
    );

    // Пустой и bogus относительные пути.
    let empty_path = job_request_value("bad-path", vec![job_item_value(&photo, "")], None);
    expect_err(
        crate::control::start_job(empty_path.to_string()),
        "invalid_settings",
    );
    let dots_only = job_request_value("dots", vec![job_item_value(&photo, "..")], None);
    expect_err(
        crate::control::start_job(dots_only.to_string()),
        "invalid_settings",
    );

    // Битый JSON.
    expect_err(
        crate::control::start_job("{bad".to_owned()),
        "invalid_settings",
    );

    // Невалидный run_policy (max_concurrency=0).
    let mut bad_policy = ok_request.clone();
    bad_policy["job_id"] = json!("bad-policy");
    bad_policy["run_policy"]["max_concurrency"] = json!(0);
    expect_err(
        crate::control::start_job(bad_policy.to_string()),
        "invalid_settings",
    );

    // Невалидный photo_flow_input.logical_cores=0.
    let mut bad_flow = ok_request.clone();
    bad_flow["job_id"] = json!("bad-flow");
    bad_flow["photo_flow_input"] = serde_json::to_value(control_flow_input()).unwrap();
    bad_flow["photo_flow_input"]["logical_cores"] = json!(0);
    expect_err(
        crate::control::start_job(bad_flow.to_string()),
        "invalid_settings",
    );

    // Невалидная температурная политика внутри photo_flow_input (resume >= stop при override).
    let mut bad_flow_policy = ok_request.clone();
    bad_flow_policy["job_id"] = json!("bad-flow-policy");
    bad_flow_policy["photo_flow_input"] = serde_json::to_value(control_flow_input()).unwrap();
    bad_flow_policy["photo_flow_input"]["thermal_policy"]["enabled"] = json!(true);
    bad_flow_policy["photo_flow_input"]["thermal_policy"]["resume_override_enabled"] = json!(true);
    bad_flow_policy["photo_flow_input"]["thermal_policy"]["stop_celsius"] = json!(45);
    bad_flow_policy["photo_flow_input"]["thermal_policy"]["resume_celsius"] = json!(45);
    expect_err(
        crate::control::start_job(bad_flow_policy.to_string()),
        "invalid_settings",
    );

    // Невалидная верхнеуровневая thermal_policy.
    let mut bad_top_thermal = ok_request.clone();
    bad_top_thermal["job_id"] = json!("bad-top-thermal");
    bad_top_thermal["thermal_policy"] = json!({
        "enabled": true,
        "stop_celsius": 45,
        "resume_override_enabled": true,
        "resume_celsius": 50,
    });
    expect_err(
        crate::control::start_job(bad_top_thermal.to_string()),
        "invalid_settings",
    );

    // Ни одна ошибка не создала задание и не отправила событие.
    assert!(listener.drain().is_empty());
    let listed = parse_value(&crate::control::list_jobs().unwrap());
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["job_id"], "dup");

    // "../x" не отклоняется, а санитизируется до "x" без обхода каталога.
    let traversal = job_request_value("trav", vec![job_item_value(&photo, "../x")], None);
    let traversal_response =
        parse_value(&crate::control::start_job(traversal.to_string()).unwrap());
    assert_eq!(
        traversal_response["manifest"]["items"][0]["relative_output_path"],
        "x"
    );
    let traversal_manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("trav".to_owned()).unwrap()).unwrap();
    assert_eq!(traversal_manifest.items[0].relative_output_path, "x");
    assert!(
        !traversal_manifest.items[0]
            .relative_output_path
            .contains("..")
    );
    let _ = listener.drain();
}

#[test]
fn control_pause_and_resume_job() {
    let _guard = lock_control();
    let listener = register_listener();

    let request = two_item_job_request(
        "j1",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let started = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(started["flow_decision"]["workers"], 2);
    let _ = listener.drain();

    // Пауза пользователя.
    let paused = parse_value(&crate::control::pause_job("j1".to_owned()).unwrap());
    assert_eq!(paused["job_id"], "j1");
    assert_eq!(paused["changed"], true);
    assert_eq!(paused["manifest"]["state"], "paused");
    assert_eq!(paused["manifest"]["user_paused"], true);
    assert_eq!(paused["manifest"]["thermal_hold"], false);
    assert_eq!(paused["manifest"]["pause_reason"], "user");
    assert_eq!(paused["flow_decision"]["workers"], 0);

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["state"], "paused");
    assert_eq!(event["job_state"], "paused");
    assert_eq!(event["pause_reason"], "user");
    assert_eq!(event["resumed"], false);
    assert_eq!(event["parallel_workers"], 0);
    assert_eq!(event["flow_decision"]["workers"], 0);
    assert_eq!(event["message"], "Пауза пользователя");

    // Повторная пауза: changed=false, без события.
    let paused_again = parse_value(&crate::control::pause_job("j1".to_owned()).unwrap());
    assert_eq!(paused_again["changed"], false);
    assert_eq!(paused_again["manifest"]["state"], "paused");
    assert!(listener.drain().is_empty());

    // Возобновление пользователем.
    let resumed = parse_value(&crate::control::resume_job("j1".to_owned()).unwrap());
    assert_eq!(resumed["changed"], true);
    assert_eq!(resumed["manifest"]["state"], "running");
    assert_eq!(resumed["manifest"]["user_paused"], false);
    assert_eq!(resumed["manifest"]["pause_reason"], Value::Null);
    assert_eq!(resumed["flow_decision"]["workers"], 2);

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert!(event["state"].is_null());
    assert_eq!(event["job_state"], "running");
    assert_eq!(event["resumed"], true);
    assert!(event["pause_reason"].is_null());
    assert_eq!(event["parallel_workers"], 2);
    assert_eq!(event["flow_decision"]["workers"], 2);
    assert_eq!(event["message"], "Возобновлено");

    // Повторное возобновление: changed=false, без события.
    let resumed_again = parse_value(&crate::control::resume_job("j1".to_owned()).unwrap());
    assert_eq!(resumed_again["changed"], false);
    assert_eq!(resumed_again["manifest"]["state"], "running");
    assert!(listener.drain().is_empty());

    // Неизвестный job_id → invalid_settings.
    expect_err(
        crate::control::pause_job("missing".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::control::resume_job("missing".to_owned()),
        "invalid_settings",
    );
    expect_err(
        crate::control::job_manifest("missing".to_owned()),
        "invalid_settings",
    );
}

#[test]
fn control_thermal_event_pause_stay_resume() {
    let _guard = lock_control();
    let listener = register_listener();

    let policy_response = parse_value(
        &crate::control::set_thermal_policy(
            json!({
                "enabled": true,
                "stop_celsius": 45,
                "resume_override_enabled": false,
                "resume_celsius": 42,
            })
            .to_string(),
        )
        .unwrap(),
    );
    assert_eq!(policy_response["thermal_policy"]["enabled"], true);
    assert_eq!(policy_response["thermal_policy"]["stop_celsius"], 45);
    assert_eq!(policy_response["effective_resume_celsius"], 42);
    assert_eq!(policy_response["thermal_paused"], false);
    assert_eq!(policy_response["changed_job_ids"], json!([]));

    let request = two_item_job_request(
        "j1",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let started = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(started["flow_decision"]["workers"], 2);
    let _ = listener.drain();

    // 45.1 °C ≥ 45 °C → Pause.
    let pause = parse_value(&crate::control::thermal_event(451).unwrap());
    assert_eq!(pause["decision"], "pause");
    assert_eq!(pause["thermal_paused"], true);
    assert_eq!(pause["effective_resume_celsius"], 42);
    assert_eq!(pause["changed_job_ids"], json!(["j1"]));
    assert_close(pause["thermal_temp_c"].as_f64().unwrap(), 45.1);

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["state"], "paused");
    assert_eq!(event["job_state"], "paused");
    assert_eq!(event["pause_reason"], "thermal");
    assert_eq!(event["resumed"], false);
    assert_close(event["thermal_temp_c"].as_f64().unwrap(), 45.1);
    assert_eq!(event["flow_decision"]["workers"], 0);
    assert_eq!(event["parallel_workers"], 0);
    assert_eq!(event["message"], "Температурная пауза");

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Paused);
    assert!(manifest.thermal_hold);
    assert!(!manifest.user_paused);
    assert_eq!(manifest.pause_reason, Some(PauseReason::Thermal));

    // 45.2 °C в уже активной паузе → Stay, без changed и событий.
    let stay = parse_value(&crate::control::thermal_event(452).unwrap());
    assert_eq!(stay["decision"], "stay");
    assert_eq!(stay["thermal_paused"], true);
    assert_eq!(stay["changed_job_ids"], json!([]));
    assert_close(stay["thermal_temp_c"].as_f64().unwrap(), 45.2);
    assert!(listener.drain().is_empty());

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Paused);
    assert!(manifest.thermal_hold);

    // 42.0 °C ≤ 42 °C → Resume.
    let resume = parse_value(&crate::control::thermal_event(420).unwrap());
    assert_eq!(resume["decision"], "resume");
    assert_eq!(resume["thermal_paused"], false);
    assert_eq!(resume["effective_resume_celsius"], 42);
    assert_eq!(resume["changed_job_ids"], json!(["j1"]));
    assert_close(resume["thermal_temp_c"].as_f64().unwrap(), 42.0);

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["job_state"], "running");
    assert_eq!(event["resumed"], true);
    assert!(event["state"].is_null());
    assert!(event["pause_reason"].is_null());
    assert_eq!(event["message"], "Температурная пауза снята");

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Running);
    assert!(!manifest.thermal_hold);
    assert!(!manifest.user_paused);
    assert_eq!(manifest.pause_reason, None);
}

#[test]
fn control_thermal_and_user_pause_independence() {
    let _guard = lock_control();
    let listener = register_listener();

    let _ = crate::control::set_thermal_policy(
        json!({
            "enabled": true,
            "stop_celsius": 45,
            "resume_override_enabled": false,
            "resume_celsius": 42,
        })
        .to_string(),
    )
    .unwrap();

    let request = two_item_job_request(
        "j1",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let started = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(started["manifest"]["state"], "running");
    let _ = listener.drain();

    // Пользовательская пауза.
    let paused = parse_value(&crate::control::pause_job("j1".to_owned()).unwrap());
    assert_eq!(paused["changed"], true);
    assert_eq!(paused["manifest"]["state"], "paused");
    assert_eq!(paused["manifest"]["user_paused"], true);
    let _ = listener.drain();

    // Жарко: температурная пауза добавляется поверх пользовательской.
    let hot = parse_value(&crate::control::thermal_event(455).unwrap());
    assert_eq!(hot["decision"], "pause");
    assert_eq!(hot["changed_job_ids"], json!(["j1"]));
    let events = listener.drain();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["state"], "paused");
    assert_eq!(events[0]["pause_reason"], "thermal");
    assert_eq!(events[0]["resumed"], false);

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Paused);
    assert!(manifest.user_paused);
    assert!(manifest.thermal_hold);
    assert_eq!(manifest.pause_reason, Some(PauseReason::Thermal));

    // Остыло: температурная пауза снимается, но пользовательская остаётся.
    let cooled = parse_value(&crate::control::thermal_event(420).unwrap());
    assert_eq!(cooled["decision"], "resume");
    assert_eq!(cooled["thermal_paused"], false);
    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["state"], "paused");
    assert_eq!(event["job_state"], "paused");
    assert_eq!(event["pause_reason"], "user");
    assert_eq!(event["resumed"], false);

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Paused);
    assert!(manifest.user_paused);
    assert!(!manifest.thermal_hold);
    assert_eq!(manifest.pause_reason, Some(PauseReason::User));

    // Пользователь жмёт «Продолжить» — теперь задание реально running.
    let resumed = parse_value(&crate::control::resume_job("j1".to_owned()).unwrap());
    assert_eq!(resumed["changed"], true);
    assert_eq!(resumed["manifest"]["state"], "running");
    assert_eq!(resumed["manifest"]["user_paused"], false);
    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["job_state"], "running");
    assert_eq!(event["resumed"], true);
    assert!(event["pause_reason"].is_null());

    let manifest: JobManifest =
        serde_json::from_str(&crate::control::job_manifest("j1".to_owned()).unwrap()).unwrap();
    assert_eq!(manifest.state, JobState::Running);
    assert!(!manifest.user_paused);
    assert!(!manifest.thermal_hold);
}

#[test]
fn control_pause_all_and_resume_all() {
    let _guard = lock_control();
    let listener = register_listener();

    let _ = crate::control::start_job(single_item_job_request("a", None).to_string()).unwrap();
    let _ = crate::control::start_job(single_item_job_request("b", None).to_string()).unwrap();
    let _ = listener.drain();

    let paused = parse_value(&crate::control::pause_all().unwrap());
    assert_eq!(paused["changed_job_ids"], json!(["a", "b"]));
    let jobs = paused["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        assert_eq!(job["changed"], true);
        assert_eq!(job["manifest"]["state"], "paused");
        assert_eq!(job["manifest"]["user_paused"], true);
        assert_eq!(job["manifest"]["pause_reason"], "user");
    }
    let events = listener.drain();
    assert_eq!(events.len(), 2);
    for event in &events {
        assert_eq!(event["state"], "paused");
        assert_eq!(event["job_state"], "paused");
        assert_eq!(event["pause_reason"], "user");
        assert_eq!(event["resumed"], false);
        assert_eq!(event["message"], "Пауза всех заданий");
    }

    // Повторный pause_all ничего не меняет.
    let paused_again = parse_value(&crate::control::pause_all().unwrap());
    assert_eq!(paused_again["changed_job_ids"], json!([]));
    for job in paused_again["jobs"].as_array().unwrap() {
        assert_eq!(job["changed"], false);
    }
    assert!(listener.drain().is_empty());

    let resumed = parse_value(&crate::control::resume_all().unwrap());
    assert_eq!(resumed["changed_job_ids"], json!(["a", "b"]));
    for job in resumed["jobs"].as_array().unwrap() {
        assert_eq!(job["changed"], true);
        assert_eq!(job["manifest"]["state"], "running");
        assert_eq!(job["manifest"]["user_paused"], false);
    }
    let events = listener.drain();
    assert_eq!(events.len(), 2);
    for event in &events {
        assert_eq!(event["job_state"], "running");
        assert_eq!(event["resumed"], true);
        assert!(event["state"].is_null());
        assert!(event["pause_reason"].is_null());
        assert_eq!(event["message"], "Возобновление всех заданий");
    }

    let resumed_again = parse_value(&crate::control::resume_all().unwrap());
    assert_eq!(resumed_again["changed_job_ids"], json!([]));
    for job in resumed_again["jobs"].as_array().unwrap() {
        assert_eq!(job["changed"], false);
    }
    assert!(listener.drain().is_empty());
}

#[test]
fn control_cancel_job() {
    let _guard = lock_control();
    let listener = register_listener();

    let request = two_item_job_request(
        "jc",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let started = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(started["manifest"]["state"], "running");
    let _ = listener.drain();

    let cancelled = parse_value(&crate::control::cancel_job("jc".to_owned()).unwrap());
    assert_eq!(cancelled["job_id"], "jc");
    assert_eq!(cancelled["changed"], true);
    assert_eq!(cancelled["manifest"]["state"], "cancelled");
    assert_eq!(cancelled["manifest"]["user_paused"], false);
    assert_eq!(cancelled["manifest"]["thermal_hold"], false);
    assert!(cancelled["manifest"]["pause_reason"].is_null());
    assert!(cancelled["flow_decision"].is_null());
    let items = cancelled["manifest"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["state"], "cancelled");
        assert_eq!(item["error"]["code"], "cancelled");
    }

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["state"], "cancelled");
    assert_eq!(event["job_state"], "cancelled");
    assert_eq!(event["resumed"], false);
    assert_eq!(event["parallel_workers"], 0);
    assert!(event["flow_decision"].is_null());
    assert_close(event["overall_percent"].as_f64().unwrap(), 100.0);
    assert_eq!(event["message"], "Отменено пользователем");

    let events_after_cancel: Vec<Value> = listener.drain();
    assert!(events_after_cancel.is_empty());

    // Повторная отмена: changed=false, без события.
    let cancelled_again = parse_value(&crate::control::cancel_job("jc".to_owned()).unwrap());
    assert_eq!(cancelled_again["changed"], false);
    assert_eq!(cancelled_again["manifest"]["state"], "cancelled");
    assert!(listener.drain().is_empty());

    expect_err(
        crate::control::cancel_job("missing".to_owned()),
        "invalid_settings",
    );
}

#[test]
fn control_set_power_mode() {
    let _guard = lock_control();
    let listener = register_listener();

    let request = single_item_job_request(
        "jp",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let started = parse_value(&crate::control::start_job(request.to_string()).unwrap());
    assert_eq!(started["flow_decision"]["workers"], 2);
    assert_eq!(started["flow_decision"]["threads_per_worker"], 2);
    let _ = listener.drain();

    // Ступень 5 → maximum, применяется к активному заданию.
    let response = parse_value(&crate::control::set_power_mode(5).unwrap());
    assert_eq!(response["power_mode"], "maximum");
    assert_eq!(response["number"], 5);
    assert_eq!(response["changed_job_ids"], json!(["jp"]));
    let jobs = response["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["job_id"], "jp");
    assert_eq!(jobs[0]["changed"], true);
    assert_eq!(jobs[0]["manifest"]["state"], "running");
    assert_eq!(jobs[0]["flow_decision"]["workers"], 2);
    assert_eq!(jobs[0]["flow_decision"]["threads_per_worker"], 4);

    let events = listener.drain();
    assert_eq!(events.len(), 1);
    let event = event_value(&events, 0);
    assert_eq!(event["job_id"], "jp");
    assert_eq!(event["power_mode"], "maximum");
    assert_eq!(event["resumed"], false);
    assert_eq!(event["job_state"], "running");
    assert_eq!(event["flow_decision"]["workers"], 2);
    assert_eq!(event["flow_decision"]["threads_per_worker"], 4);
    assert_eq!(
        event["message"],
        "Ступень мощности изменена; применится к следующему файлу"
    );

    // Та же ступень повторно: changed=false, без события.
    let same = parse_value(&crate::control::set_power_mode(5).unwrap());
    assert_eq!(same["power_mode"], "maximum");
    assert_eq!(same["number"], 5);
    assert_eq!(same["changed_job_ids"], json!([]));
    assert_eq!(same["jobs"][0]["changed"], false);
    assert!(listener.drain().is_empty());

    // Невалидные ступени.
    expect_err(crate::control::set_power_mode(0), "invalid_settings");
    expect_err(crate::control::set_power_mode(6), "invalid_settings");
}

#[test]
fn control_power_threads_and_table() {
    let _guard = lock_control();

    assert_eq!(crate::control::power_threads(1, 8).unwrap(), 1);
    assert_eq!(crate::control::power_threads(2, 8).unwrap(), 2);
    assert_eq!(crate::control::power_threads(3, 8).unwrap(), 4);
    assert_eq!(crate::control::power_threads(4, 8).unwrap(), 6);
    assert_eq!(crate::control::power_threads(5, 8).unwrap(), 8);

    assert_eq!(
        crate::control::power_threads_table(8).unwrap(),
        vec![1, 2, 4, 6, 8]
    );
    assert_eq!(
        crate::control::power_threads_table(4).unwrap(),
        vec![1, 2, 3, 4, 4]
    );

    expect_err(crate::control::power_threads(0, 8), "invalid_settings");
    expect_err(crate::control::power_threads(6, 8), "invalid_settings");
    expect_err(crate::control::power_threads(3, 0), "invalid_settings");
    expect_err(crate::control::power_threads(1, 0), "invalid_settings");
    expect_err(crate::control::power_threads_table(0), "invalid_settings");
}

#[test]
fn control_thermal_policy_validation() {
    let _guard = lock_control();

    let valid_json = json!({
        "enabled": true,
        "stop_celsius": 45,
        "resume_override_enabled": false,
        "resume_celsius": 42,
    })
    .to_string();
    let response = parse_value(&crate::control::set_thermal_policy(valid_json).unwrap());
    assert_eq!(
        response["thermal_policy"],
        json!({
            "enabled": true,
            "stop_celsius": 45,
            "resume_override_enabled": false,
            "resume_celsius": 42,
        })
    );
    assert_eq!(response["effective_resume_celsius"], 42);
    assert_eq!(response["thermal_paused"], false);
    assert_eq!(response["changed_job_ids"], json!([]));

    // При resume_override_enabled=false ручной resume_celsius игнорируется (авто 42).
    let ignored_manual = json!({
        "enabled": true,
        "stop_celsius": 45,
        "resume_override_enabled": false,
        "resume_celsius": 50,
    })
    .to_string();
    let response = parse_value(&crate::control::set_thermal_policy(ignored_manual).unwrap());
    assert_eq!(response["effective_resume_celsius"], 42);

    // override=true и resume >= stop → invalid_settings.
    let same_pair = json!({
        "enabled": true,
        "stop_celsius": 45,
        "resume_override_enabled": true,
        "resume_celsius": 45,
    })
    .to_string();
    expect_err(
        crate::control::set_thermal_policy(same_pair),
        "invalid_settings",
    );

    let higher_resume = json!({
        "enabled": true,
        "stop_celsius": 45,
        "resume_override_enabled": true,
        "resume_celsius": 47,
    })
    .to_string();
    expect_err(
        crate::control::set_thermal_policy(higher_resume),
        "invalid_settings",
    );

    // Порог вне диапазона 30..=50 → invalid_settings.
    let too_high = json!({"stop_celsius": 51}).to_string();
    expect_err(
        crate::control::set_thermal_policy(too_high),
        "invalid_settings",
    );
    let too_low = json!({"stop_celsius": 29}).to_string();
    expect_err(
        crate::control::set_thermal_policy(too_low),
        "invalid_settings",
    );

    // Битый JSON.
    expect_err(
        crate::control::set_thermal_policy("{bad".to_owned()),
        "invalid_settings",
    );

    // Ошибочные вызовы не изменили действующую политику (stop=45, enabled=true).
    let boundary = parse_value(&crate::control::thermal_event(450).unwrap());
    assert_eq!(boundary["decision"], "pause");
    assert_eq!(boundary["thermal_paused"], true);
    assert_close(boundary["thermal_temp_c"].as_f64().unwrap(), 45.0);
}

#[test]
fn control_list_snapshot_and_clear_listener() {
    let _guard = lock_control();
    let listener = register_listener();

    let _ = crate::control::start_job(
        single_item_job_request(
            "j1",
            Some(serde_json::to_value(control_flow_input()).unwrap()),
        )
        .to_string(),
    )
    .unwrap();
    let _ = crate::control::start_job(single_item_job_request("j2", None).to_string()).unwrap();
    assert_eq!(listener.drain().len(), 2);

    // list_jobs: оба задания с актуальным состоянием.
    let listed = parse_value(&crate::control::list_jobs().unwrap());
    let jobs = listed.as_array().unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0]["job_id"], "j1");
    assert_eq!(jobs[0]["changed"], false);
    assert_eq!(jobs[0]["manifest"]["state"], "running");
    assert_eq!(jobs[0]["flow_decision"]["workers"], 2);
    assert_eq!(jobs[1]["job_id"], "j2");
    assert_eq!(jobs[1]["changed"], false);
    assert_eq!(jobs[1]["manifest"]["state"], "running");
    assert!(jobs[1]["flow_decision"].is_null());

    // job_snapshot: без изменения состояния.
    let snapshot = parse_value(&crate::control::job_snapshot("j1".to_owned()).unwrap());
    assert_eq!(snapshot["job_id"], "j1");
    assert_eq!(snapshot["changed"], false);
    assert_eq!(snapshot["manifest"]["state"], "running");
    assert_eq!(snapshot["flow_decision"]["workers"], 2);
    expect_err(
        crate::control::job_snapshot("missing".to_owned()),
        "invalid_settings",
    );

    // clear_progress_listener: true затем false.
    let cleared = parse_value(&crate::control::clear_progress_listener().unwrap());
    assert_eq!(cleared["cleared"], true);
    let cleared_again = parse_value(&crate::control::clear_progress_listener().unwrap());
    assert_eq!(cleared_again["cleared"], false);

    // После снятия листенера события никуда не доставляются.
    let paused = parse_value(&crate::control::pause_job("j1".to_owned()).unwrap());
    assert_eq!(paused["changed"], true);
    assert!(listener.drain().is_empty());

    // Повторная регистрация нового листенера снова доставляет события.
    let listener2 = register_listener();
    let resumed = parse_value(&crate::control::resume_job("j1".to_owned()).unwrap());
    assert_eq!(resumed["changed"], true);
    let events = listener2.drain();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["job_id"], "j1");
    assert_eq!(events[0]["resumed"], true);
    assert_eq!(events[0]["job_state"], "running");
}

#[test]
fn control_start_job_with_disabled_thermal_policy_clears_stale_hold() {
    let _guard = lock_control();
    let listener = register_listener();

    let _ = crate::control::set_thermal_policy(
        json!({
            "enabled": true,
            "stop_celsius": 45,
            "resume_override_enabled": false,
            "resume_celsius": 42,
        })
        .to_string(),
    )
    .unwrap();
    let old = single_item_job_request(
        "old",
        Some(serde_json::to_value(control_flow_input()).unwrap()),
    );
    let _ = crate::control::start_job(old.to_string()).unwrap();
    let paused = parse_value(&crate::control::thermal_event(460).unwrap());
    assert_eq!(paused["decision"], "pause");
    let old_manifest = parse_value(&crate::control::job_manifest("old".to_owned()).unwrap());
    assert_eq!(old_manifest["state"], "paused");
    assert_eq!(old_manifest["thermal_hold"], true);
    let _ = listener.drain();

    // Новый start_job с выключенной политикой снимает залипшую температурную паузу
    // и у существующих заданий, и не ставит на паузу новое.
    let mut next = single_item_job_request("new", None);
    next["thermal_policy"] = json!({"enabled": false});
    let started = parse_value(&crate::control::start_job(next.to_string()).unwrap());
    assert_eq!(started["manifest"]["state"], "running");
    let old_after = parse_value(&crate::control::job_manifest("old".to_owned()).unwrap());
    assert_eq!(old_after["state"], "running");
    assert_eq!(old_after["thermal_hold"], false);
    let events = listener.drain();
    let old_resumed = events
        .iter()
        .find(|event| event["job_id"] == "old")
        .expect("нет события о снятии температурной паузы у старого задания");
    assert_eq!(old_resumed["resumed"], true);
    assert_eq!(old_resumed["job_state"], "running");

    let stay = parse_value(&crate::control::thermal_event(460).unwrap());
    assert_eq!(stay["decision"], "stay");
    assert_eq!(stay["thermal_paused"], false);
    assert_eq!(stay["changed_job_ids"], json!([]));
}

#[test]
fn scanner_ingest_deduplicates_ids_within_batch() {
    let _guard = scanner_guard();
    let first = sample_scan_item("dup", MediaKind::Photo, "jpg", 100, "Pictures/1", "1", 1);
    let mut second = first.clone();
    second.size_bytes = 200;
    let batch = serde_json::to_string(&vec![first, second]).unwrap();
    let response = parse_value(&crate::scanner::ingest_media(batch).unwrap());
    assert_eq!(response, json!({"indexed": 1, "total": 1}));
    // Последняя запись батча перекрывает предыдущую (upsert).
    let query = parse_value(&crate::scanner::query_selection("{}".to_owned()).unwrap());
    assert_eq!(query["items"][0]["size_bytes"], 200);
}

#[test]
fn events_overall_percent_counts_paused_and_finalized_pending() {
    // Пауза не завершает элемент: прогресс активных ограничен pending + paused.
    let with_paused = shrink_pipeline::JobCounts {
        total: 2,
        pending: 1,
        paused: 1,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&with_paused, 5.0, false)),
        99.0,
    );
    // Финализация не даёт 100, если остались незавершённые элементы.
    let partial = shrink_pipeline::JobCounts {
        total: 2,
        succeeded: 1,
        pending: 1,
        ..shrink_pipeline::JobCounts::default()
    };
    assert_close(
        f64::from(crate::events::overall_percent(&partial, 0.0, true)),
        50.0,
    );
}

// ---------------------------------------------------------------------------
// Шаг 29: probe_features (дополнения по пути/fd для фото и видео)
// ---------------------------------------------------------------------------

fn probe_jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut segment = vec![0xFF, marker];
    let len = u16::try_from(payload.len() + 2).unwrap();
    segment.extend_from_slice(&len.to_be_bytes());
    segment.extend_from_slice(payload);
    segment
}

fn probe_test_exif(with_gps: bool) -> Vec<u8> {
    let mut payload = b"Exif\0\0".to_vec();
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&8u32.to_le_bytes());
    if with_gps {
        tiff.extend_from_slice(&1u16.to_le_bytes());
        tiff.extend_from_slice(&0x8825u16.to_le_bytes());
        tiff.extend_from_slice(&4u16.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&0u32.to_le_bytes());
    } else {
        tiff.extend_from_slice(&0u16.to_le_bytes());
    }
    tiff.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&tiff);
    payload
}

fn probe_test_jpeg() -> Vec<u8> {
    let mut jpeg = vec![0xFF, 0xD8];
    jpeg.extend_from_slice(&probe_jpeg_segment(0xE1, &probe_test_exif(true)));
    let xmp = b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF><rdf:Description hdrgm:Version=\"1.0\" GCamera:MotionPhoto=\"1\"/></rdf:RDF></x:xmpmeta>";
    jpeg.extend_from_slice(&probe_jpeg_segment(0xE1, xmp));
    jpeg.extend_from_slice(&probe_jpeg_segment(0xE2, b"ICC_PROFILE\0fake-icc-profile"));
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    jpeg
}

#[test]
fn probe_features_photo_jpeg_markers_path_and_fd() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("with_features.jpg");
    std::fs::write(&path, probe_test_jpeg()).unwrap();

    let request = json!({
        "media_id": "photo-1",
        "kind": "photo",
        "path": path.to_string_lossy(),
    })
    .to_string();
    let value = parse_value(&crate::features::probe_features(request).unwrap());
    assert_eq!(value["media_id"], "photo-1");
    assert_eq!(value["kind"], "photo");
    assert_eq!(value["probe"]["format"], "jpeg");
    assert_eq!(value["probe"]["decodable"], true);
    assert_eq!(value["probe"]["ultra_hdr"], true);
    assert_eq!(value["probe"]["has_icc_profile"], true);
    let features: Vec<&str> = value["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for expected in [
        "motion_photo",
        "ultra_hdr_gainmap",
        "icc_profile",
        "exif_xmp",
        "gps_location",
    ] {
        assert!(
            features.contains(&expected),
            "нет {expected} в {features:?}"
        );
    }

    // Путь без расширения через fd (`/proc/self/fd/<fd>`).
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let file = std::fs::File::open(&path).unwrap();
        let fd_request = json!({
            "media_id": "photo-fd",
            "kind": "photo",
            "fd": file.as_raw_fd(),
            "format_hint": "jpg",
        })
        .to_string();
        let fd_value = parse_value(&crate::features::probe_features(fd_request).unwrap());
        assert_eq!(fd_value["media_id"], "photo-fd");
        assert_eq!(fd_value["probe"]["format"], "jpeg");
        let fd_features: Vec<&str> = fd_value["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert!(fd_features.contains(&"gps_location"));
        assert!(fd_features.contains(&"ultra_hdr_gainmap"));
    }
}

#[test]
fn probe_features_typed_errors_for_bad_requests_and_missing_files() {
    // Нет ни path, ни fd.
    expect_err(
        crate::features::probe_features(r#"{"kind":"photo"}"#.to_owned()),
        "invalid_settings",
    );
    // Некорректный JSON/kind.
    expect_err(
        crate::features::probe_features(r#"{"kind":"audio","path":"x"}"#.to_owned()),
        "invalid_settings",
    );
    // Отрицательный fd.
    expect_err(
        crate::features::probe_features(r#"{"kind":"photo","fd":-1}"#.to_owned()),
        "invalid_settings",
    );
    // Отсутствующий файл фото → io (не пустой список дополнений).
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.jpg");
    let missing_request = json!({"kind": "photo", "path": missing.to_string_lossy()}).to_string();
    expect_err(crate::features::probe_features(missing_request), "io");
    // Отсутствующий файл видео → io.
    let missing_video = json!({"kind": "video", "path": missing.to_string_lossy()}).to_string();
    expect_err(crate::features::probe_features(missing_video), "io");
    // Существующий файл видео, но несуществующий ffprobe → engine.
    let existing_video = dir.path().join("dummy.mp4");
    std::fs::write(&existing_video, b"not a real mp4").unwrap();
    let bad_probe_request = json!({
        "kind": "video",
        "path": existing_video.to_string_lossy(),
        "ffprobe_path": "/nonexistent/ffprobe-shrink-test",
    })
    .to_string();
    expect_err(crate::features::probe_features(bad_probe_request), "engine");
}

#[test]
#[ignore = "требует host ffmpeg/ffprobe (шаг 29: probe_features_real_fixtures)"]
fn probe_features_real_fixtures() {
    let ffmpeg = if let Ok(path) = std::env::var("SHRINK_FFMPEG") {
        std::path::PathBuf::from(path)
    } else {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let path = root.join("native/host/bin/ffmpeg");
        if !path.exists() {
            eprintln!("SKIPPED: host ffmpeg не найден (native/host/bin/ffmpeg)");
            return;
        }
        path
    };
    let ffmpeg_str = ffmpeg.to_string_lossy().into_owned();
    let run_ffmpeg = |args: &[&str]| {
        let output = std::process::Command::new(&ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(args)
            .output()
            .expect("запуск host ffmpeg");
        assert!(
            output.status.success(),
            "ffmpeg {:?} упал: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let dir = tempfile::tempdir().unwrap();

    // Реальный AVIF через libaom (битность 8, размеры 64×48, декодируемость).
    let avif = dir.path().join("probe.avif");
    let avif_str = avif.to_string_lossy().into_owned();
    run_ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "mandelbrot=size=64x48:rate=1",
        "-frames:v",
        "1",
        "-c:v",
        "libaom-av1",
        "-crf",
        "30",
        "-cpu-used",
        "8",
        "-f",
        "avif",
        &avif_str,
    ]);
    let avif_value = parse_value(
        &crate::features::probe_features(
            json!({"media_id": "avif-1", "kind": "photo", "path": avif_str}).to_string(),
        )
        .unwrap(),
    );
    assert_eq!(avif_value["probe"]["format"], "avif");
    assert_eq!(avif_value["probe"]["width"], 64);
    assert_eq!(avif_value["probe"]["height"], 48);
    assert_eq!(avif_value["probe"]["decodable"], true);
    assert_eq!(avif_value["probe"]["bit_depth"], 8);
    assert_eq!(avif_value["probe"]["has_icc_profile"], false);

    // Реальный JPEG XL через libjxl: классификация jxl + decodable (G5.3).
    let jxl = dir.path().join("probe.jxl");
    let jxl_str = jxl.to_string_lossy().into_owned();
    run_ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "mandelbrot=size=64x48:rate=1",
        "-frames:v",
        "1",
        "-c:v",
        "libjxl",
        "-distance",
        "1.0",
        "-f",
        "image2",
        jxl_str.as_str(),
    ]);
    let jxl_value = parse_value(
        &crate::features::probe_features(
            json!({"media_id": "jxl-1", "kind": "photo", "path": jxl_str}).to_string(),
        )
        .unwrap(),
    );
    assert_eq!(jxl_value["media_id"], "jxl-1");
    assert_eq!(jxl_value["probe"]["format"], "jxl");
    assert_eq!(jxl_value["probe"]["decodable"], true);
    assert_eq!(jxl_value["probe"]["ultra_hdr"], false);

    // Реальное HDR10-видео (10-бит, PQ/BT.2020).
    let hdr = dir.path().join("hdr10.mp4");
    let hdr_str = hdr.to_string_lossy().into_owned();
    run_ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=160x120:rate=10",
        "-t",
        "1",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p10le",
        "-x264-params",
        "colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc",
        "-color_range",
        "tv",
        "-color_primaries",
        "bt2020",
        "-color_trc",
        "smpte2084",
        "-colorspace",
        "bt2020nc",
        &hdr_str,
    ]);
    let hdr_value = parse_value(
        &crate::features::probe_features(
            json!({
                "media_id": "hdr-1",
                "kind": "video",
                "path": hdr_str,
                "ffmpeg_path": ffmpeg_str,
            })
            .to_string(),
        )
        .unwrap(),
    );
    assert_eq!(hdr_value["media_id"], "hdr-1");
    assert_eq!(hdr_value["kind"], "video");
    assert_eq!(hdr_value["probe"]["width"], 160);
    assert_eq!(hdr_value["probe"]["height"], 120);
    assert_eq!(hdr_value["probe"]["video_codec"], "h264");
    let hdr_features: Vec<&str> = hdr_value["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(
        hdr_features.contains(&"hdr10"),
        "нет hdr10 в {hdr_features:?}"
    );

    // Реальное видео с 5.1 AAC → spatial_audio.
    let spatial = dir.path().join("spatial.mp4");
    let spatial_str = spatial.to_string_lossy().into_owned();
    run_ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=160x120:rate=10",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:sample_rate=48000",
        "-t",
        "1",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-ac",
        "6",
        "-b:a",
        "192k",
        &spatial_str,
    ]);
    let spatial_value = parse_value(
        &crate::features::probe_features(
            json!({
                "kind": "video",
                "path": spatial_str,
                "ffmpeg_path": ffmpeg_str,
            })
            .to_string(),
        )
        .unwrap(),
    );
    let spatial_features: Vec<&str> = spatial_value["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(
        spatial_features.contains(&"spatial_audio"),
        "нет spatial_audio в {spatial_features:?}"
    );
    assert_eq!(spatial_value["probe"]["audio_streams"], 1);
}

#[test]
#[ignore = "требует host ffmpeg/ffprobe (шаг 39.1: реальный Rust-раннер)"]
fn real_runner_converts_photo_and_video_with_events() {
    let _guard = lock_control();
    let Some(ffmpeg) = host_ffmpeg_for_runner() else {
        eprintln!("SKIPPED: host ffmpeg не найден");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out_root = dir.path().join("out");
    let photo_in = dir.path().join("photo_in.png");
    let video_in = dir.path().join("video_in.mp4");
    run_host_ffmpeg(
        &ffmpeg,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=64x48:r=1",
            "-frames:v",
            "1",
            photo_in.to_str().unwrap(),
        ],
    );
    run_host_ffmpeg(
        &ffmpeg,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x120:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
            "-t",
            "1.2",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-shortest",
            video_in.to_str().unwrap(),
        ],
    );
    let listener = register_listener();
    let mut photo_media = media_item("rp1", MediaKind::Photo, "photo_in.png", "png", 1024);
    photo_media.width = 64;
    photo_media.height = 48;
    let mut video_media = media_item("rv1", MediaKind::Video, "video_in.mp4", "mp4", 4096);
    video_media.width = 160;
    video_media.height = 120;
    video_media.duration_ms = 1200;
    let photo_settings = PhotoSettings {
        codec: PhotoCodec::Webp,
        quality: 80,
        effort: 4,
        ..PhotoSettings::default()
    };
    let video_settings = VideoSettings {
        encoder: shrink_core::VideoEncoder::SvtAv1,
        container: Container::Mp4,
        rate: VideoRate::Crf { crf: 44 },
        preset: 10,
        bit_depth: shrink_core::BitDepth::Eight,
        film_grain: 0,
        denoise: 0,
        sharpen: 0,
        deband: false,
        audio: AudioSettings {
            codec: AudioCodec::Copy,
            bitrate_kbps: 96,
        },
        ..VideoSettings::default()
    };
    let flow = PhotoFlowInput {
        logical_cores: 2,
        queued_photos: 1,
        ..PhotoFlowInput::default()
    };
    let request = json!({
        "job_id": "real-photo-video",
        "created_at_ms": 1,
        "output_root": out_root.to_string_lossy(),
        "ffmpeg_path": ffmpeg.to_string_lossy(),
        "items": [
            {
                "media": serde_json::to_value(&photo_media).unwrap(),
                "relative_output_path": "p/out.webp",
                "input_path": photo_in.to_string_lossy(),
            },
            {
                "media": serde_json::to_value(&video_media).unwrap(),
                "relative_output_path": "v/out.mp4",
                "input_path": video_in.to_string_lossy(),
            }
        ],
        "photo_settings": serde_json::to_value(&photo_settings).unwrap(),
        "video_settings": serde_json::to_value(&video_settings).unwrap(),
        "run_policy": {
            "max_concurrency": 2,
            "charging_only": false,
            "min_battery_percent": 0,
            "max_fgs_minutes": 360,
            "power_mode": "balanced",
            "smart_photo_parallelism": true,
        },
        "photo_flow_input": serde_json::to_value(&flow).unwrap(),
    })
    .to_string();
    let started = parse_value(&crate::control::start_job(request).unwrap());
    assert_eq!(started["manifest"]["state"], "running");
    assert_eq!(started["flow_decision"]["workers"], 1);

    let manifest = wait_for_job_state(
        "real-photo-video",
        &["completed", "partially_completed", "failed", "cancelled"],
        90,
    );
    assert_eq!(manifest["state"], "completed", "manifest={manifest}");
    let items = manifest["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["state"], "succeeded", "item={item}");
        assert!(item["actual_bytes"].as_u64().unwrap() > 0);
    }
    let photo_out = out_root.join("p/out.webp");
    let video_out = out_root.join("v/out.mp4");
    assert!(photo_out.metadata().unwrap().len() > 0);
    assert!(video_out.metadata().unwrap().len() > 0);
    // ffprobe результата видео: av1.
    let ffprobe = ffmpeg.with_file_name("ffprobe");
    let probe = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
        ])
        .arg(&video_out)
        .output()
        .unwrap();
    assert!(probe.status.success());
    assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), "av1");
    assert_no_staging_files(&out_root);

    let events = listener.drain();
    assert!(
        events
            .iter()
            .any(|event| event["item_id"] == "rv1" && event["progress"].as_f64().unwrap() > 0.0),
        "events={events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| event["item_id"] == "rp1" && event["state"] == "converting")
    );
    assert!(
        events
            .iter()
            .any(|event| event["item_id"] == "rp1" && event["state"] == "succeeded")
    );
    assert!(
        events
            .iter()
            .any(|event| event["job_state"] == "completed" && event["overall_percent"] == 100.0)
    );
}

#[test]
#[ignore = "требует host ffmpeg (шаг 39.1: реальная пауза/возобновление/отмена)"]
fn real_runner_pause_resume_cancel_same_process_and_cleanup() {
    let _guard = lock_control();
    let Some(ffmpeg) = host_ffmpeg_for_runner() else {
        eprintln!("SKIPPED: host ffmpeg не найден");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out_root = dir.path().join("out");
    let video_in = dir.path().join("long.mp4");
    run_host_ffmpeg(
        &ffmpeg,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x120:rate=12",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
            "-t",
            "4",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-shortest",
            video_in.to_str().unwrap(),
        ],
    );
    let video_settings = VideoSettings {
        encoder: shrink_core::VideoEncoder::SvtAv1,
        container: Container::Mp4,
        rate: VideoRate::Crf { crf: 50 },
        preset: 11,
        bit_depth: shrink_core::BitDepth::Eight,
        film_grain: 0,
        denoise: 0,
        sharpen: 0,
        deband: false,
        audio: AudioSettings {
            codec: AudioCodec::Copy,
            bitrate_kbps: 96,
        },
        ..VideoSettings::default()
    };
    let listener = register_listener();

    // --- Пауза/возобновление ---
    let mut video_media = media_item("pause-v1", MediaKind::Video, "long.mp4", "mp4", 4096);
    video_media.width = 160;
    video_media.height = 120;
    video_media.duration_ms = 4000;
    let pause_request = json!({
        "job_id": "real-pause",
        "created_at_ms": 1,
        "output_root": out_root.to_string_lossy(),
        "ffmpeg_path": ffmpeg.to_string_lossy(),
        "items": [{
            "media": serde_json::to_value(&video_media).unwrap(),
            "relative_output_path": "pause/out.mp4",
            "input_path": video_in.to_string_lossy(),
        }],
        "video_settings": serde_json::to_value(&video_settings).unwrap(),
        "run_policy": {
            "max_concurrency": 1, "charging_only": false, "min_battery_percent": 0,
            "max_fgs_minutes": 360, "power_mode": "balanced", "smart_photo_parallelism": true,
        },
    })
    .to_string();
    let _ = crate::control::start_job(pause_request).unwrap();
    let staging = out_root.join("pause/.shrink-part-out.mp4");
    wait_for_job_item_state("real-pause", 0, &["converting"], 30);
    wait_until(
        30,
        "staging-файл и активный ffmpeg-процесс",
        || staging.exists() && find_child_pid_with_cmdline(".shrink-part-out.mp4").is_some(),
    );
    let pid = find_child_pid_with_cmdline(".shrink-part-out.mp4").unwrap();
    let paused = parse_value(&crate::control::pause_job("real-pause".to_owned()).unwrap());
    assert_eq!(paused["manifest"]["user_paused"], true);
    assert_eq!(paused["manifest"]["items"][0]["state"], "paused");
    wait_until(5, "SIGSTOP (T) ffmpeg-процесса", || {
        shrink_exec::is_pid_stopped(pid)
    });
    std::thread::sleep(std::time::Duration::from_millis(250));
    let size_paused = staging.metadata().map_or(0, |meta| meta.len());
    std::thread::sleep(std::time::Duration::from_millis(700));
    let size_after = staging.metadata().map_or(0, |meta| meta.len());
    assert_eq!(size_paused, size_after, "staging не должен расти на паузе");
    assert!(
        shrink_exec::is_pid_stopped(pid),
        "процесс должен оставаться остановленным"
    );

    let resumed = parse_value(&crate::control::resume_job("real-pause".to_owned()).unwrap());
    assert_eq!(resumed["manifest"]["state"], "running");
    assert_eq!(resumed["manifest"]["items"][0]["state"], "converting");
    wait_until(5, "SIGCONT (не T) того же PID", || {
        !shrink_exec::is_pid_stopped(pid)
    });
    let manifest = wait_for_job_state(
        "real-pause",
        &["completed", "partially_completed", "failed", "cancelled"],
        90,
    );
    assert_eq!(manifest["state"], "completed", "manifest={manifest}");
    assert_eq!(manifest["items"][0]["state"], "succeeded");
    let pause_out = out_root.join("pause/out.mp4");
    assert!(pause_out.metadata().unwrap().len() > 0);
    assert_no_staging_files(&out_root);
    let events = listener.drain();
    assert!(
        events
            .iter()
            .any(|event| event["job_state"] == "paused" && event["pause_reason"] == "user")
    );
    assert!(events.iter().any(|event| event["resumed"] == true));
    assert!(
        events
            .iter()
            .any(|event| event["item_id"] == "pause-v1" && event["state"] == "succeeded")
    );

    // --- Отмена ---
    let mut cancel_media = media_item("cancel-v1", MediaKind::Video, "long.mp4", "mp4", 4096);
    cancel_media.width = 160;
    cancel_media.height = 120;
    cancel_media.duration_ms = 4000;
    let cancel_request = json!({
        "job_id": "real-cancel",
        "created_at_ms": 1,
        "output_root": out_root.to_string_lossy(),
        "ffmpeg_path": ffmpeg.to_string_lossy(),
        "items": [{
            "media": serde_json::to_value(&cancel_media).unwrap(),
            "relative_output_path": "cancel/out.mp4",
            "input_path": video_in.to_string_lossy(),
        }],
        "video_settings": serde_json::to_value(&video_settings).unwrap(),
        "run_policy": {
            "max_concurrency": 1, "charging_only": false, "min_battery_percent": 0,
            "max_fgs_minutes": 360, "power_mode": "balanced", "smart_photo_parallelism": true,
        },
    })
    .to_string();
    let _ = crate::control::start_job(cancel_request).unwrap();
    let cancel_staging = out_root.join("cancel/.shrink-part-out.mp4");
    wait_until(30, "staging отменяемого задания", || {
        cancel_staging.exists()
    });
    let cancel_pid = find_child_pid_with_cmdline(".shrink-part-out.mp4");
    let cancelled = parse_value(&crate::control::cancel_job("real-cancel".to_owned()).unwrap());
    assert_eq!(cancelled["manifest"]["state"], "cancelled");
    assert_eq!(cancelled["manifest"]["items"][0]["state"], "cancelled");
    wait_until(
        10,
        "остановка и уборка отменённого ffmpeg",
        || {
            !cancel_staging.exists()
                && cancel_pid
                    .is_none_or(|pid| !std::path::Path::new(&format!("/proc/{pid}")).exists())
        },
    );
    assert!(!out_root.join("cancel/out.mp4").exists());
    assert_no_staging_files(&out_root);
    // Повторная отмена и снимок остаются cancelled.
    assert_eq!(
        parse_value(&crate::control::cancel_job("real-cancel".to_owned()).unwrap())["changed"],
        false
    );
    let snap = parse_value(&crate::control::job_snapshot("real-cancel".to_owned()).unwrap());
    assert_eq!(snap["manifest"]["state"], "cancelled");
}

fn host_ffmpeg_for_runner() -> Option<std::path::PathBuf> {
    if let Ok(path) = std::env::var("SHRINK_FFMPEG") {
        return Some(std::path::PathBuf::from(path));
    }
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let path = root.join("native/host/bin/ffmpeg");
    path.exists().then_some(path)
}

fn run_host_ffmpeg(ffmpeg: &std::path::Path, args: &[&str]) {
    let output = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .output()
        .expect("запуск host ffmpeg");
    assert!(
        output.status.success(),
        "ffmpeg {:?} упал: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

fn wait_until(timeout_secs: u64, what: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    while std::time::Instant::now() < deadline {
        if predicate() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("таймаут ожидания: {what}");
}

fn wait_for_job_state(job_id: &str, expected: &[&str], timeout_secs: u64) -> Value {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    loop {
        let snap = parse_value(&crate::control::job_snapshot(job_id.to_owned()).unwrap());
        let state = snap["manifest"]["state"].as_str().unwrap_or("");
        if expected.contains(&state) {
            return snap["manifest"].clone();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "таймаут ожидания состояния {expected:?} для {job_id}, последнее: {snap}"
        );
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

fn wait_for_job_item_state(job_id: &str, index: usize, expected: &[&str], timeout_secs: u64) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    loop {
        let snap = parse_value(&crate::control::job_snapshot(job_id.to_owned()).unwrap());
        let state = snap["manifest"]["items"][index]["state"]
            .as_str()
            .unwrap_or("");
        if expected.contains(&state) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "таймаут ожидания состояния элемента {expected:?} для {job_id}, последнее: {snap}"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn find_child_pid_with_cmdline(needle: &str) -> Option<i32> {
    let proc_root = std::path::Path::new("/proc");
    let entries = std::fs::read_dir(proc_root).ok()?;
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else {
            continue;
        };
        let Ok(cmdline) = std::fs::read_to_string(entry.path().join("cmdline")) else {
            continue;
        };
        if cmdline.contains(needle) && cmdline.contains("ffmpeg") {
            return Some(pid);
        }
    }
    None
}

fn assert_no_staging_files(root: &std::path::Path) {
    if !root.exists() {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(".shrink-part"))
            {
                panic!("остался staging-файл: {}", path.display());
            }
        }
    }
}

#[test]
#[ignore = "требует host ffmpeg (шаг 39.1: PhotoFlowDecision ограничивает воркеры)"]
fn real_runner_photo_flow_decision_limits_parallel_workers() {
    let _guard = lock_control();
    let Some(ffmpeg) = host_ffmpeg_for_runner() else {
        eprintln!("SKIPPED: host ffmpeg не найден");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out_root = dir.path().join("out");
    let listener = register_listener();
    let mut items = Vec::new();
    for index in 0..3 {
        let input = dir.path().join(format!("photo_{index}.png"));
        run_host_ffmpeg(
            &ffmpeg,
            &[
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=32x24:r=1",
                "-frames:v",
                "1",
                input.to_str().unwrap(),
            ],
        );
        let media = media_item(
            &format!("flow-p{index}"),
            MediaKind::Photo,
            &format!("photo_{index}.png"),
            "png",
            512,
        );
        items.push(json!({
            "media": serde_json::to_value(&media).unwrap(),
            "relative_output_path": format!("p{index}/out.webp"),
            "input_path": input.to_string_lossy(),
        }));
    }
    let photo_settings = PhotoSettings {
        codec: PhotoCodec::Webp,
        quality: 75,
        effort: 4,
        ..PhotoSettings::default()
    };
    // smart_enabled=false → PhotoFlowDecision.workers=1 → раннер не должен
    // запускать больше одного фото-воркера одновременно.
    let flow = PhotoFlowInput {
        smart_enabled: false,
        logical_cores: 4,
        queued_photos: 3,
        ..PhotoFlowInput::default()
    };
    let request = json!({
        "job_id": "real-flow",
        "created_at_ms": 1,
        "output_root": out_root.to_string_lossy(),
        "ffmpeg_path": ffmpeg.to_string_lossy(),
        "items": items,
        "photo_settings": serde_json::to_value(&photo_settings).unwrap(),
        "run_policy": {
            "max_concurrency": 4, "charging_only": false, "min_battery_percent": 0,
            "max_fgs_minutes": 360, "power_mode": "fast", "smart_photo_parallelism": true,
        },
        "photo_flow_input": serde_json::to_value(&flow).unwrap(),
    })
    .to_string();
    let started = parse_value(&crate::control::start_job(request).unwrap());
    assert_eq!(started["flow_decision"]["workers"], 1);
    assert_eq!(started["flow_decision"]["threads_per_worker"], 4);
    let manifest = wait_for_job_state(
        "real-flow",
        &["completed", "partially_completed", "failed", "cancelled"],
        60,
    );
    assert_eq!(manifest["state"], "completed", "manifest={manifest}");
    for item in manifest["items"].as_array().unwrap() {
        assert_eq!(item["state"], "succeeded");
    }
    for index in 0..3 {
        assert!(out_root.join(format!("p{index}/out.webp")).exists());
    }
    assert_no_staging_files(&out_root);
    let events = listener.drain();
    let max_active = events
        .iter()
        .filter_map(|event| event["active_workers"].as_u64())
        .max()
        .unwrap_or(0);
    assert!(
        max_active <= 1,
        "active_workers={max_active} > flow.workers=1; events={events:?}"
    );
    assert!(events.iter().any(|event| event["parallel_workers"] == 1));
    assert!(events.iter().any(|event| event["job_state"] == "completed"));
}
