//! Фильтры отбора выбранных медиа и агрегаты.

use serde::{Deserialize, Serialize};

use crate::model::{MediaItem, MediaKind};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionQuery {
    /// Пусто = оба типа. Значения нормализуются и дедуплицируются при матчинге.
    #[serde(default)]
    pub kinds: Vec<MediaKind>,
    /// Нижняя граница даты (включительно), мс UTC.
    #[serde(default)]
    pub date_from_ms: Option<i64>,
    /// Верхняя граница даты (включительно), мс UTC.
    #[serde(default)]
    pub date_to_ms: Option<i64>,
    #[serde(default)]
    pub min_size_bytes: Option<u64>,
    #[serde(default)]
    pub max_size_bytes: Option<u64>,
    /// Полные пути папок или имена bucket'ов; пусто = все папки.
    #[serde(default)]
    pub folders: Vec<String>,
    /// Форматы/расширения (jpg, mp4, heic, ...); пусто = все.
    #[serde(default)]
    pub formats: Vec<String>,
    /// Точный набор id (для сохранённого выбора/агрегатов); пусто = без ограничения.
    #[serde(default)]
    pub ids: Vec<String>,
    /// Подстрочный поиск по имени файла/папке без учёта регистра.
    #[serde(default)]
    pub text_query: Option<String>,
}

fn normalize_folder(s: &str) -> String {
    s.trim().replace('\\', "/").trim_matches('/').to_lowercase()
}

fn normalize_format(s: &str) -> String {
    s.trim().trim_start_matches('.').to_ascii_lowercase()
}

impl SelectionQuery {
    #[must_use]
    pub fn matches(&self, item: &MediaItem) -> bool {
        if !self.kinds.is_empty() && !self.kinds.contains(&item.kind) {
            return false;
        }
        if !self.ids.is_empty() && !self.ids.contains(&item.id) {
            return false;
        }
        if let Some(text) = self
            .text_query
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            let needle = text.to_lowercase();
            let in_name = item.display_name.to_lowercase().contains(&needle);
            let in_folder = item.folder.to_lowercase().contains(&needle);
            if !in_name && !in_folder {
                return false;
            }
        }
        let date = item.effective_date_ms();
        if let Some(from) = self.date_from_ms
            && date < from
        {
            return false;
        }
        if let Some(to) = self.date_to_ms
            && date > to
        {
            return false;
        }
        if let Some(min) = self.min_size_bytes
            && item.size_bytes < min
        {
            return false;
        }
        if let Some(max) = self.max_size_bytes
            && item.size_bytes > max
        {
            return false;
        }
        if !self.folders.is_empty() {
            let full = normalize_folder(&item.folder);
            let bucket = normalize_folder(&item.bucket);
            let matched = self.folders.iter().any(|f| {
                let n = normalize_folder(f);
                !n.is_empty() && (full == n || bucket == n || full.starts_with(&format!("{n}/")))
            });
            if !matched {
                return false;
            }
        }
        if !self.formats.is_empty() {
            let fmt = normalize_format(&item.format);
            let ext = item
                .display_name
                .rsplit_once('.')
                .map(|(_, e)| normalize_format(e))
                .unwrap_or_default();
            let matched = self
                .formats
                .iter()
                .map(|f| normalize_format(f))
                .any(|f| !f.is_empty() && (fmt == f || ext == f));
            if !matched {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionStats {
    pub count: usize,
    pub photos: usize,
    pub videos: usize,
    pub total_bytes: u64,
}

#[must_use]
pub fn filter_items(items: &[MediaItem], query: &SelectionQuery) -> Vec<MediaItem> {
    items.iter().filter(|i| query.matches(i)).cloned().collect()
}

#[must_use]
pub fn aggregate(items: &[MediaItem]) -> SelectionStats {
    let mut stats = SelectionStats::default();
    for item in items {
        stats.count += 1;
        match item.kind {
            MediaKind::Photo => stats.photos += 1,
            MediaKind::Video => stats.videos += 1,
        }
        stats.total_bytes = stats.total_bytes.saturating_add(item.size_bytes);
    }
    stats
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::features::FeatureId;

    fn sample(
        id: &str,
        kind: MediaKind,
        folder: &str,
        bucket: &str,
        size: u64,
        date: i64,
        format: &str,
    ) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: String::new(),
            kind,
            display_name: format!("{id}.{format}"),
            folder: folder.to_owned(),
            bucket: bucket.to_owned(),
            capture_date_ms: date,
            date_added_ms: date,
            size_bytes: size,
            width: 100,
            height: 100,
            duration_ms: 0,
            mime: String::new(),
            format: format.to_owned(),
            root_folder: None,
            companion_uris: Vec::new(),
            features: Vec::<FeatureId>::new(),
        }
    }

    fn items() -> Vec<MediaItem> {
        vec![
            sample("a", MediaKind::Photo, "Pictures/1", "1", 100, 1_000, "jpg"),
            sample("b", MediaKind::Photo, "Pictures/2", "2", 500, 2_000, "png"),
            sample("c", MediaKind::Video, "Movies/1", "1", 5_000, 3_000, "mp4"),
        ]
    }

    #[test]
    fn filters_by_kind_date_size_folder_format() {
        let all = items();
        let q = SelectionQuery {
            kinds: vec![MediaKind::Photo],
            date_from_ms: Some(1_500),
            date_to_ms: Some(2_500),
            min_size_bytes: Some(400),
            max_size_bytes: Some(600),
            folders: vec!["pictures/2/".to_owned()],
            formats: vec![".PNG".to_owned()],
            ..Default::default()
        };
        let res = filter_items(&all, &q);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, "b");
    }

    #[test]
    fn filters_by_ids_and_text_query() {
        let all = items();
        let by_ids = SelectionQuery {
            ids: vec!["a".to_owned(), "c".to_owned()],
            ..Default::default()
        };
        let res = filter_items(&all, &by_ids);
        assert_eq!(
            res.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "c"]
        );
        let by_text = SelectionQuery {
            text_query: Some("pictures/2".to_owned()),
            ..Default::default()
        };
        let res = filter_items(&all, &by_text);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].id, "b");
    }

    #[test]
    fn folder_filter_matches_subfolders_and_bucket() {
        let all = items();
        let q = SelectionQuery {
            folders: vec!["Pictures".to_owned()],
            ..Default::default()
        };
        let ids: Vec<_> = filter_items(&all, &q).into_iter().map(|i| i.id).collect();
        assert_eq!(ids, vec!["a", "b"]);
        let q = SelectionQuery {
            folders: vec!["1".to_owned()],
            ..Default::default()
        };
        let ids: Vec<_> = filter_items(&all, &q).into_iter().map(|i| i.id).collect();
        assert_eq!(ids, vec!["a", "c"]);
    }

    #[test]
    fn fallback_to_date_added_when_capture_missing() {
        let mut it = sample("x", MediaKind::Video, "Movies", "Movies", 1, 0, "mkv");
        it.date_added_ms = 9_000;
        let q = SelectionQuery {
            date_from_ms: Some(8_000),
            ..Default::default()
        };
        assert!(q.matches(&it));
    }

    #[test]
    fn aggregate_counts_and_bytes() {
        let stats = aggregate(&items());
        assert_eq!(stats.count, 3);
        assert_eq!(stats.photos, 2);
        assert_eq!(stats.videos, 1);
        assert_eq!(stats.total_bytes, 5_600);
    }

    proptest! {
        #[test]
        fn filtered_count_never_exceeds_total(sizes in proptest::collection::vec(0u64..10_000, 0..30)) {
            let list: Vec<_> = sizes.iter().enumerate()
                .map(|(i, s)| sample(&format!("id{i}"), MediaKind::Photo, "Pictures", "Pictures", *s, 0, "jpg"))
                .collect();
            let q = SelectionQuery { min_size_bytes: Some(500), ..Default::default() };
            let filtered = filter_items(&list, &q);
            prop_assert!(filtered.len() <= list.len());
            prop_assert!(filtered.iter().all(|i| i.size_bytes >= 500));
            prop_assert_eq!(aggregate(&filtered).count, filtered.len());
        }
    }
}
