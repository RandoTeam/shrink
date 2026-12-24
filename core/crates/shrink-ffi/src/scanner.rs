//! Rust-индекс медиа: загрузка батчей из Kotlin, фильтрация и агрегаты.

use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::json;
use shrink_core::{MediaItem, SelectionQuery, SelectionStats, aggregate, filter_items};

use crate::api::{FfiError, parse_json, to_json};

static INDEX: OnceLock<Mutex<Vec<MediaItem>>> = OnceLock::new();

fn index_lock() -> MutexGuard<'static, Vec<MediaItem>> {
    INDEX
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Debug, Deserialize)]
struct QueryRequest {
    #[serde(flatten)]
    query: SelectionQuery,
}

#[derive(Debug, Serialize)]
struct QueryResponse {
    items: Vec<MediaItem>,
    stats: SelectionStats,
}

#[derive(Debug, Serialize)]
struct IngestResponse {
    indexed: usize,
    total: usize,
}

#[derive(Debug, Serialize)]
struct ClearResponse {
    ok: bool,
    cleared: usize,
}

/// Добавляет/обновляет записи в Rust-индексе (upsert по `id`).
///
/// Вход: JSON-массив `MediaItem[]`; выход: `{"indexed": N, "total": M}`.
#[uniffi::export]
pub fn ingest_media(batch_json: String) -> Result<String, FfiError> {
    let batch: Vec<MediaItem> = parse_json("ingest_media", &batch_json)?;
    if let Some(empty) = batch.iter().find(|item| item.id.trim().is_empty()) {
        return Err(FfiError::invalid(format!(
            "ingest_media: пустой id у файла «{}»",
            empty.display_name
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut guard = index_lock();
    for item in &batch {
        seen.insert(item.id.clone());
        if let Some(existing) = guard.iter_mut().find(|entry| entry.id == item.id) {
            *existing = item.clone();
        } else {
            guard.push(item.clone());
        }
    }
    // `indexed` — число уникальных id в батче (при дублях внутри батча последняя
    // запись перекрывает предыдущую, а счётчик не завышается).
    let response = IngestResponse {
        indexed: seen.len(),
        total: guard.len(),
    };
    to_json(&response)
}

/// Сбрасывает Rust-индекс (например, при отзыве прав).
#[uniffi::export]
pub fn clear_index() -> Result<String, FfiError> {
    let mut guard = index_lock();
    let cleared = guard.len();
    guard.clear();
    drop(guard);
    to_json(&ClearResponse { ok: true, cleared })
}

/// Фильтрует индекс по `SelectionQuery` и считает агрегаты.
///
/// Вход: JSON `{kinds?: [], date_from_ms?, date_to_ms?, min_size_bytes?, max_size_bytes?, folders?, formats?, ids?, text_query?}`
/// (поля `SelectionQuery`); выход: `{"items": [...], "stats": {count, photos, videos, total_bytes}}`.
#[uniffi::export]
pub fn query_selection(query_json: String) -> Result<String, FfiError> {
    let request: QueryRequest = parse_json("query_selection", &query_json)?;
    let guard = index_lock();
    let items = filter_items(&guard, &request.query);
    let stats = aggregate(&items);
    drop(guard);
    to_json(&QueryResponse { items, stats })
}

/// Текущее состояние индекса (для smoke-тестов и диагностики).
#[uniffi::export]
pub fn index_stats() -> Result<String, FfiError> {
    let guard = index_lock();
    let stats = aggregate(&guard);
    drop(guard);
    let value = json!({
        "count": stats.count,
        "photos": stats.photos,
        "videos": stats.videos,
        "total_bytes": stats.total_bytes,
    });
    to_json(&value)
}
