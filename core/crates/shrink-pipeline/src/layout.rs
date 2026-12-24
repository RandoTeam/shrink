//! Планировщик раскладки результатов с зеркалированием структуры папок.
//!
//! По умолчанию (`MirrorSource`) повторяет относительную структуру папок выбранного
//! корня: `Pictures/1/a.jpg` (корень `Pictures`) → `<назначение>/1/a.avif`.
//! Пользователь может переопределить раскладку: `Flat`, `ByMediaType`, `CustomRules`
//! с приоритетом «файл → исходная папка → тип медиа → зеркалирование».

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use shrink_core::{MediaItem, MediaKind};

use crate::publish::{sanitize_relative_path, sanitize_segment, unique_relative_path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "match", rename_all = "snake_case")]
pub enum LayoutRule {
    /// Конкретный файл → подпапка назначения.
    File { media_id: String, subfolder: String },
    /// Исходная папка (полный путь или bucket) → подпапка назначения.
    Folder {
        source_folder: String,
        subfolder: String,
    },
    /// Тип медиа → подпапка назначения.
    MediaType { kind: MediaKind, subfolder: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "policy", rename_all = "snake_case")]
pub enum OutputLayoutConfig {
    /// Зеркалировать относительную структуру папок выбранного корня (по умолчанию).
    #[default]
    MirrorSource,
    /// Все файлы в корень назначения.
    Flat,
    /// Фото и видео — в заданные подпапки назначения (плоско внутри них).
    ByMediaType {
        photo_subfolder: String,
        video_subfolder: String,
    },
    /// Пользовательские правила с приоритетом «файл → папка → тип → зеркалирование».
    CustomRules { rules: Vec<LayoutRule> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutRequest {
    pub items: Vec<MediaItem>,
    pub layout: OutputLayoutConfig,
    pub photo_extension: String,
    pub video_extension: String,
    /// Уже существующие относительные пути в папке назначения (для уникализации).
    #[serde(default)]
    pub existing_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutEntry {
    pub media_id: String,
    pub kind: MediaKind,
    /// Путь относительно корня назначения, например `1/a.avif`.
    pub relative_path: String,
    pub file_name: String,
    /// Папка назначения относительно корня (`""` — корень).
    pub target_folder: String,
    pub source_folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSummary {
    pub path: String,
    pub depth: usize,
    /// Сколько файлов лежит непосредственно в этой папке.
    pub file_count: usize,
    /// Суммарный исходный размер этих файлов (байт).
    pub source_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutPlan {
    pub entries: Vec<LayoutEntry>,
    /// Папки в отсортированном виде (для предпросмотра дерева).
    pub folders: Vec<FolderSummary>,
    /// Последовательности создания папок (от родителя к потомку).
    pub mkdir_sequences: Vec<Vec<String>>,
}

fn normalize_dir(raw: &str) -> String {
    sanitize_relative_path(raw).unwrap_or_default()
}

fn normalized_lower(s: &str) -> String {
    s.trim().replace('\\', "/").trim_matches('/').to_lowercase()
}

fn folder_matches(rule_folder: &str, item: &MediaItem) -> bool {
    let n = normalized_lower(rule_folder);
    if n.is_empty() {
        return false;
    }
    let full = normalized_lower(&item.folder);
    let bucket = normalized_lower(&item.bucket);
    full == n || bucket == n || full.starts_with(&format!("{n}/"))
}

/// Относительный подпуть для `MirrorSource`.
fn mirror_subpath(item: &MediaItem) -> String {
    let folder = sanitize_relative_path(&item.folder).unwrap_or_default();
    let root = item
        .root_folder
        .as_deref()
        .and_then(sanitize_relative_path)
        .unwrap_or_default();

    let folder_segs: Vec<&str> = folder.split('/').filter(|s| !s.is_empty()).collect();
    let root_segs: Vec<&str> = root.split('/').filter(|s| !s.is_empty()).collect();

    if !root_segs.is_empty() && folder_segs.len() >= root_segs.len() {
        let prefix_matches = root_segs
            .iter()
            .zip(folder_segs.iter())
            .all(|(r, f)| r.to_lowercase() == f.to_lowercase());
        if prefix_matches {
            return folder_segs[root_segs.len()..].join("/");
        }
    } else if root_segs.is_empty() {
        // Файл выбран без корня: используем имя его непосредственной папки (bucket).
        let bucket = sanitize_segment(&item.bucket, "");
        if !bucket.is_empty() {
            return bucket;
        }
        return folder_segs.last().copied().unwrap_or("").to_owned();
    }

    // Корень не является предком папки файла (несогласованные данные):
    // безопасно используем bucket / последний сегмент, но не полный путь.
    let bucket = sanitize_segment(&item.bucket, "");
    if bucket.is_empty() {
        folder_segs.last().copied().unwrap_or("").to_owned()
    } else {
        bucket
    }
}

fn rule_target_folder(item: &MediaItem, rules: &[LayoutRule]) -> Option<String> {
    // 1. Правило файла.
    for rule in rules {
        if let LayoutRule::File {
            media_id,
            subfolder,
        } = rule
            && media_id == &item.id
        {
            return Some(normalize_dir(subfolder));
        }
    }
    // 2. Правило исходной папки.
    for rule in rules {
        if let LayoutRule::Folder {
            source_folder,
            subfolder,
        } = rule
            && folder_matches(source_folder, item)
        {
            return Some(normalize_dir(subfolder));
        }
    }
    // 3. Правило типа медиа.
    for rule in rules {
        if let LayoutRule::MediaType { kind, subfolder } = rule
            && *kind == item.kind
        {
            return Some(normalize_dir(subfolder));
        }
    }
    None
}

fn target_folder(item: &MediaItem, layout: &OutputLayoutConfig) -> String {
    match layout {
        OutputLayoutConfig::MirrorSource => mirror_subpath(item),
        OutputLayoutConfig::Flat => String::new(),
        OutputLayoutConfig::ByMediaType {
            photo_subfolder,
            video_subfolder,
        } => match item.kind {
            MediaKind::Photo => normalize_dir(photo_subfolder),
            MediaKind::Video => normalize_dir(video_subfolder),
        },
        OutputLayoutConfig::CustomRules { rules } => {
            rule_target_folder(item, rules).unwrap_or_else(|| mirror_subpath(item))
        }
    }
}

fn output_file_name(item: &MediaItem, kind_ext: &str) -> String {
    let base = if item.display_name.trim().is_empty() {
        item.id.as_str()
    } else {
        item.display_name.as_str()
    };
    let stem_raw = match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => stem,
        _ => base,
    };
    let stem = sanitize_segment(stem_raw, "file");
    let ext = sanitize_segment(
        kind_ext
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str(),
        "bin",
    );
    format!("{stem}.{ext}")
}

/// Строит план раскладки: пути, папки, последовательности mkdir.
/// Никогда не допускает перезаписи: коллизии с `existing_paths` и между элементами
/// получают суффикс ` (1)`, ` (2)`, … (регистронезависимо).
#[must_use]
pub fn plan_layout(request: &LayoutRequest) -> LayoutPlan {
    let photo_ext = request.photo_extension.as_str();
    let video_ext = request.video_extension.as_str();
    let mut used: BTreeSet<String> = BTreeSet::new();
    for existing in &request.existing_paths {
        if let Some(clean) = sanitize_relative_path(existing) {
            used.insert(clean.to_lowercase());
        }
    }

    let mut entries = Vec::with_capacity(request.items.len());
    let mut folder_stats: BTreeMap<String, (usize, u64)> = BTreeMap::new();

    for item in &request.items {
        let ext = match item.kind {
            MediaKind::Photo => photo_ext,
            MediaKind::Video => video_ext,
        };
        let file_name = output_file_name(item, ext);
        let folder = target_folder(item, &request.layout);
        let desired = if folder.is_empty() {
            file_name.clone()
        } else {
            format!("{folder}/{file_name}")
        };
        let relative_path = unique_relative_path(&mut used, &desired);
        let (resolved_folder, resolved_name) = match relative_path.rsplit_once('/') {
            Some((d, f)) => (d.to_owned(), f.to_owned()),
            None => (String::new(), relative_path.clone()),
        };
        if !resolved_folder.is_empty() {
            // Фиксируем статистику по всем папкам-предкам (непосредственный файл — в своей папке).
            let entry = folder_stats
                .entry(resolved_folder.clone())
                .or_insert((0, 0));
            entry.0 += 1;
            entry.1 = entry.1.saturating_add(item.size_bytes);
        }
        entries.push(LayoutEntry {
            media_id: item.id.clone(),
            kind: item.kind,
            relative_path,
            file_name: resolved_name,
            target_folder: resolved_folder,
            source_folder: item.folder.clone(),
        });
    }

    let folders: Vec<FolderSummary> = folder_stats
        .iter()
        .map(|(path, (file_count, source_bytes))| FolderSummary {
            path: path.clone(),
            depth: path.split('/').count(),
            file_count: *file_count,
            source_bytes: *source_bytes,
        })
        .collect();

    let mut mkdir_seen: BTreeSet<String> = BTreeSet::new();
    let mut mkdir_sequences: Vec<Vec<String>> = Vec::new();
    for folder in &folders {
        let segs: Vec<&str> = folder.path.split('/').collect();
        for depth in 1..=segs.len() {
            let prefix = segs[..depth].join("/");
            if mkdir_seen.insert(prefix.clone()) {
                let seq: Vec<String> = segs[..depth].iter().map(|s| (*s).to_owned()).collect();
                mkdir_sequences.push(seq);
            }
        }
    }

    LayoutPlan {
        entries,
        folders,
        mkdir_sequences,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::FeatureId;

    fn item(
        id: &str,
        kind: MediaKind,
        folder: &str,
        bucket: &str,
        root: Option<&str>,
        name: &str,
    ) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: format!("content://media/{id}"),
            kind,
            display_name: name.to_owned(),
            folder: folder.to_owned(),
            bucket: bucket.to_owned(),
            capture_date_ms: 0,
            date_added_ms: 0,
            size_bytes: 1000,
            width: 100,
            height: 100,
            duration_ms: 0,
            mime: String::new(),
            format: name
                .rsplit_once('.')
                .map(|(_, e)| e.to_owned())
                .unwrap_or_default(),
            root_folder: root.map(str::to_owned),
            companion_uris: Vec::new(),
            features: Vec::<FeatureId>::new(),
        }
    }

    fn request(items: Vec<MediaItem>, layout: OutputLayoutConfig) -> LayoutRequest {
        LayoutRequest {
            items,
            layout,
            photo_extension: "avif".to_owned(),
            video_extension: "mp4".to_owned(),
            existing_paths: Vec::new(),
        }
    }

    fn paths(plan: &LayoutPlan) -> Vec<&str> {
        plan.entries
            .iter()
            .map(|e| e.relative_path.as_str())
            .collect()
    }

    #[test]
    fn layout_mirrors_pictures_1_to_5_by_default() {
        let items: Vec<_> = (1..=5)
            .map(|n| {
                item(
                    &format!("img{n}"),
                    MediaKind::Photo,
                    &format!("Pictures/{n}"),
                    &n.to_string(),
                    Some("Pictures"),
                    &format!("photo{n}.jpg"),
                )
            })
            .collect();
        let plan = plan_layout(&request(items, OutputLayoutConfig::MirrorSource));
        assert_eq!(
            paths(&plan),
            vec![
                "1/photo1.avif",
                "2/photo2.avif",
                "3/photo3.avif",
                "4/photo4.avif",
                "5/photo5.avif"
            ]
        );
        let folder_paths: Vec<_> = plan.folders.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(folder_paths, vec!["1", "2", "3", "4", "5"]);
        assert!(
            plan.folders
                .iter()
                .all(|f| f.file_count == 1 && f.source_bytes == 1000)
        );
        assert_eq!(
            plan.mkdir_sequences,
            vec![
                vec!["1".to_owned()],
                vec!["2".to_owned()],
                vec!["3".to_owned()],
                vec!["4".to_owned()],
                vec!["5".to_owned()]
            ]
        );
    }

    #[test]
    fn layout_keeps_nested_subfolders_and_files_at_root() {
        let items = vec![
            item(
                "a",
                MediaKind::Photo,
                "Pictures/1/2024",
                "1",
                Some("Pictures"),
                "a.jpg",
            ),
            item(
                "b",
                MediaKind::Photo,
                "Pictures",
                "Pictures",
                Some("Pictures"),
                "b.png",
            ),
        ];
        let plan = plan_layout(&request(items, OutputLayoutConfig::MirrorSource));
        assert_eq!(paths(&plan), vec!["1/2024/a.avif", "b.avif"]);
        assert_eq!(
            plan.mkdir_sequences,
            vec![
                vec!["1".to_owned()],
                vec!["1".to_owned(), "2024".to_owned()]
            ]
        );
        assert_eq!(plan.entries[1].target_folder, "");
    }

    #[test]
    fn layout_without_selected_root_uses_bucket_name() {
        let items = vec![
            item("a", MediaKind::Photo, "Pictures/1", "1", None, "a.jpg"),
            item(
                "b",
                MediaKind::Video,
                "DCIM/Camera",
                "Camera",
                None,
                "b.mp4",
            ),
        ];
        let plan = plan_layout(&request(items, OutputLayoutConfig::MirrorSource));
        assert_eq!(paths(&plan), vec!["1/a.avif", "Camera/b.mp4"]);
    }

    #[test]
    fn layout_flat_and_by_media_type() {
        let items = vec![
            item(
                "a",
                MediaKind::Photo,
                "Pictures/1",
                "1",
                Some("Pictures"),
                "a.jpg",
            ),
            item(
                "b",
                MediaKind::Video,
                "Pictures/2",
                "2",
                Some("Pictures"),
                "b.mp4",
            ),
        ];
        let flat = plan_layout(&request(items.clone(), OutputLayoutConfig::Flat));
        assert_eq!(paths(&flat), vec!["a.avif", "b.mp4"]);
        assert!(flat.folders.is_empty());

        let by_type = plan_layout(&request(
            items,
            OutputLayoutConfig::ByMediaType {
                photo_subfolder: "Фото".to_owned(),
                video_subfolder: "Видео/Архив".to_owned(),
            },
        ));
        assert_eq!(paths(&by_type), vec!["Фото/a.avif", "Видео/Архив/b.mp4"]);
        assert_eq!(
            by_type.mkdir_sequences,
            vec![
                vec!["Видео".to_owned()],
                vec!["Видео".to_owned(), "Архив".to_owned()],
                vec!["Фото".to_owned()]
            ]
        );
    }

    #[test]
    fn custom_rules_priority_file_then_folder_then_type_then_mirror() {
        let items = vec![
            item(
                "a",
                MediaKind::Photo,
                "Pictures/1",
                "1",
                Some("Pictures"),
                "a.jpg",
            ),
            item(
                "b",
                MediaKind::Photo,
                "Pictures/2",
                "2",
                Some("Pictures"),
                "b.jpg",
            ),
            item(
                "c",
                MediaKind::Photo,
                "Pictures/3",
                "3",
                Some("Pictures"),
                "c.jpg",
            ),
            item(
                "d",
                MediaKind::Video,
                "Pictures/3",
                "3",
                Some("Pictures"),
                "d.mp4",
            ),
        ];
        let layout = OutputLayoutConfig::CustomRules {
            rules: vec![
                LayoutRule::MediaType {
                    kind: MediaKind::Photo,
                    subfolder: "Фото".to_owned(),
                },
                LayoutRule::Folder {
                    source_folder: "2".to_owned(),
                    subfolder: "Папка2".to_owned(),
                },
                LayoutRule::File {
                    media_id: "a".to_owned(),
                    subfolder: "Особые".to_owned(),
                },
            ],
        };
        let plan = plan_layout(&request(items, layout));
        // a — правило файла; b — правило папки; c — тип; d — нет правила → зеркалирование.
        assert_eq!(
            paths(&plan),
            vec!["Особые/a.avif", "Папка2/b.avif", "Фото/c.avif", "3/d.mp4"]
        );
    }

    #[test]
    fn layout_avoids_existing_and_duplicate_names_without_overwrite() {
        let items = vec![
            item(
                "a",
                MediaKind::Photo,
                "Pictures/1",
                "1",
                Some("Pictures"),
                "a.jpg",
            ),
            item(
                "b",
                MediaKind::Photo,
                "Pictures/1",
                "1",
                Some("Pictures"),
                "a.jpg",
            ),
        ];
        let mut req = request(items, OutputLayoutConfig::MirrorSource);
        req.existing_paths = vec!["1/a.avif".to_owned()];
        let plan = plan_layout(&req);
        assert_eq!(paths(&plan), vec!["1/a (1).avif", "1/a (2).avif"]);
        assert_eq!(plan.folders[0].file_count, 2);
    }

    #[test]
    fn layout_sanitizes_dangerous_folders_and_preserves_unicode() {
        let items = vec![
            item(
                "a",
                MediaKind::Photo,
                "../Pictures/1/..",
                "1",
                Some("Pictures"),
                "фото: 2024*.jpg",
            ),
            item(
                "b",
                MediaKind::Photo,
                "Pictures/Кириллица",
                "Кириллица",
                Some("Pictures"),
                "..hidden.jpg",
            ),
        ];
        let plan = plan_layout(&request(items, OutputLayoutConfig::MirrorSource));
        assert_eq!(
            paths(&plan),
            vec!["1/фото_ 2024_.avif", "Кириллица/hidden.avif"]
        );
        assert!(plan.entries.iter().all(|e| !e.relative_path.contains("..")));
    }

    #[test]
    fn empty_items_produce_empty_plan() {
        let plan = plan_layout(&request(Vec::new(), OutputLayoutConfig::MirrorSource));
        assert!(plan.entries.is_empty());
        assert!(plan.folders.is_empty());
        assert!(plan.mkdir_sequences.is_empty());
    }

    #[test]
    fn existing_paths_are_sanitized_before_collision_check() {
        let items = vec![item(
            "a",
            MediaKind::Photo,
            "Pictures/1",
            "1",
            Some("Pictures"),
            "a.jpg",
        )];
        let mut req = request(items, OutputLayoutConfig::MirrorSource);
        req.existing_paths = vec!["../1\\A.AVIF".to_owned()];
        let plan = plan_layout(&req);
        assert_eq!(paths(&plan), vec!["1/a (1).avif"]);
    }
}
