//! Безопасные имена, уникализация без перезаписи и атомарная публикация.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PublishError {
    #[error("некорректный путь: {0}")]
    InvalidPath(String),
    #[error("файл уже существует: {}", .0.display())]
    TargetExists(PathBuf),
    #[error("ошибка файловой системы ({path}): {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

fn io_err(path: impl Into<PathBuf>, source: std::io::Error) -> PublishError {
    PublishError::Io {
        path: path.into(),
        source,
    }
}

/// Санитизирует один сегмент пути (папку или имя файла), сохраняя юникод.
#[must_use]
pub fn sanitize_segment(input: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let bad =
            ch.is_control() || matches!(ch, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*');
        out.push(if bad { '_' } else { ch });
    }
    let trimmed = out.trim().trim_matches('.').trim();
    let mut cleaned: String = trimmed.chars().take(120).collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        fallback.clone_into(&mut cleaned);
    }
    cleaned
}

/// Санитизирует относительный путь из сегментов, отбрасывая `.`/`..`/пустые.
/// Возвращает `None`, если после чистки не осталось ни одного сегмента.
#[must_use]
pub fn sanitize_relative_path(relative: &str) -> Option<String> {
    let mut parts = Vec::new();
    for raw in relative.split(['/', '\\']) {
        let seg = sanitize_segment(raw, "");
        if !seg.is_empty() {
            parts.push(seg);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn split_name(file_name: &str) -> (&str, Option<&str>) {
    match file_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => (stem, Some(ext)),
        _ => (file_name, None),
    }
}

/// Возвращает уникальный относительный путь, не конфликтующий с `used`
/// (регистронезависимо) и не перезаписывающий существующие файлы.
/// При коллизии добавляет суффикс ` (1)`, ` (2)`, … перед расширением.
pub fn unique_relative_path(used: &mut BTreeSet<String>, desired: &str) -> String {
    let key = desired.to_lowercase();
    if used.insert(key) {
        return desired.to_owned();
    }
    let (dir, file_name) = match desired.rsplit_once('/') {
        Some((d, f)) => (d.to_owned(), f.to_owned()),
        None => (String::new(), desired.to_owned()),
    };
    let (stem, ext) = split_name(&file_name);
    let mut n: u32 = 1;
    loop {
        let candidate_name = match ext {
            Some(ext) => format!("{stem} ({n}).{ext}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = if dir.is_empty() {
            candidate_name
        } else {
            format!("{dir}/{candidate_name}")
        };
        if used.insert(candidate.to_lowercase()) {
            return candidate;
        }
        n += 1;
        if n > 1_000_000 {
            // Практически недостижимо; защищает от бесконечного цикла.
            return candidate;
        }
    }
}

/// Копирует staging-файл в `final_path` атомарно (rename в пределах ФС),
/// предварительно убеждаясь, что цель не существует. Возвращает размер в байтах.
pub fn atomic_publish(staged_path: &Path, final_path: &Path) -> Result<u64, PublishError> {
    if final_path.exists() {
        return Err(PublishError::TargetExists(final_path.to_path_buf()));
    }
    if let Some(parent) = final_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
    }
    let bytes = std::fs::metadata(staged_path)
        .map_err(|e| io_err(staged_path, e))?
        .len();
    match std::fs::rename(staged_path, final_path) {
        Ok(()) => Ok(bytes),
        Err(err) if err.kind() == std::io::ErrorKind::CrossesDevices => {
            let temp_final = final_path.with_extension(format!(
                "{}.part",
                final_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or_default()
            ));
            std::fs::copy(staged_path, &temp_final).map_err(|e| io_err(&temp_final, e))?;
            std::fs::rename(&temp_final, final_path).map_err(|e| io_err(final_path, e))?;
            let _ = std::fs::remove_file(staged_path);
            Ok(bytes)
        }
        Err(err) => Err(io_err(final_path, err)),
    }
}

/// Удаляет staging-файл, игнорируя отсутствие (безопасно для отмены).
pub fn cleanup_partial(staged_path: &Path) {
    let _ = std::fs::remove_file(staged_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_preserves_unicode_and_strips_forbidden() {
        assert_eq!(sanitize_segment("Фото 2024", "folder"), "Фото 2024");
        assert_eq!(sanitize_segment("a/b\\c:d*e", "folder"), "a_b_c_d_e");
        assert_eq!(sanitize_segment("  ...  ", "folder"), "folder");
        assert_eq!(sanitize_segment("..", "folder"), "folder");
        assert_eq!(sanitize_segment("", "folder"), "folder");
        let long = "а".repeat(500);
        assert_eq!(sanitize_segment(&long, "x").chars().count(), 120);
    }

    #[test]
    fn relative_path_sanitization_drops_dots() {
        assert_eq!(sanitize_relative_path("../1/./a").as_deref(), Some("1/a"));
        assert_eq!(sanitize_relative_path(".."), None);
        assert_eq!(sanitize_relative_path(""), None);
        assert_eq!(
            sanitize_relative_path("Pictures\\1/фото").as_deref(),
            Some("Pictures/1/фото")
        );
    }

    #[test]
    fn unique_path_adds_suffix_before_extension() {
        let mut used = BTreeSet::new();
        assert_eq!(unique_relative_path(&mut used, "1/a.avif"), "1/a.avif");
        assert_eq!(unique_relative_path(&mut used, "1/a.avif"), "1/a (1).avif");
        assert_eq!(unique_relative_path(&mut used, "1/A.AVIF"), "1/A (2).AVIF");
        assert_eq!(unique_relative_path(&mut used, "a"), "a");
        assert_eq!(unique_relative_path(&mut used, "a"), "a (1)");
    }

    #[test]
    fn atomic_publish_never_overwrites_and_cleans_staging() {
        let dir = tempfile::tempdir().unwrap();
        let staged = dir.path().join("stage.part");
        std::fs::write(&staged, b"hello").unwrap();
        let target = dir.path().join("sub").join("out.avif");
        let bytes = atomic_publish(&staged, &target).unwrap();
        assert_eq!(bytes, 5);
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        assert!(!staged.exists());

        let staged2 = dir.path().join("stage2.part");
        std::fs::write(&staged2, b"new").unwrap();
        let err = atomic_publish(&staged2, &target).unwrap_err();
        assert!(matches!(err, PublishError::TargetExists(_)));
        assert_eq!(std::fs::read(&target).unwrap(), b"hello");
        cleanup_partial(&staged2);
        assert!(!staged2.exists());
    }

    #[test]
    fn cleanup_missing_file_is_ok() {
        let dir = tempfile::tempdir().unwrap();
        cleanup_partial(&dir.path().join("nope.part"));
    }
}
