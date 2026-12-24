//! Контракт выходного хранилища и локальная реализация для host-тестов/CLI.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::publish::{PublishError, atomic_publish, cleanup_partial, sanitize_relative_path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedFile {
    pub relative_path: String,
    pub absolute_path: String,
    pub bytes: u64,
    #[serde(default)]
    pub uri: Option<String>,
}

/// Интерфейс назначения результатов. На Android реализуется MediaStore/SAF sink'ами,
/// на host/CLI — `LocalFsSink`.
pub trait OutputSink {
    /// Создаёт staging-файл (вне видимой пользователю области) и возвращает его путь.
    fn stage(&self, relative_path: &str) -> Result<PathBuf, PublishError>;
    /// Атомарно публикует staging-файл по относительному пути без перезаписи.
    fn publish(&self, staged: &Path, relative_path: &str) -> Result<PublishedFile, PublishError>;
    /// Удаляет staging-файл при отмене/ошибке.
    fn abort(&self, staged: &Path);
}

static STAGE_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct LocalFsSink {
    root: PathBuf,
    staging_root: PathBuf,
}

impl LocalFsSink {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let staging_root = root.join(".shrink-staging");
        Self { root, staging_root }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn safe_relative(relative_path: &str) -> Result<String, PublishError> {
        let raw = relative_path.trim();
        if raw.is_empty()
            || raw.starts_with('/')
            || raw.starts_with('\\')
            || raw.split(['/', '\\']).any(|seg| seg == "..")
        {
            return Err(PublishError::InvalidPath(relative_path.to_owned()));
        }
        sanitize_relative_path(relative_path)
            .ok_or_else(|| PublishError::InvalidPath(relative_path.to_owned()))
    }
}

impl OutputSink for LocalFsSink {
    fn stage(&self, relative_path: &str) -> Result<PathBuf, PublishError> {
        let _ = Self::safe_relative(relative_path)?;
        std::fs::create_dir_all(&self.staging_root).map_err(|e| PublishError::Io {
            path: self.staging_root.clone(),
            source: e,
        })?;
        let n = STAGE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("stage-{}-{n}.shrink-part", std::process::id());
        let path = self.staging_root.join(name);
        std::fs::File::create(&path).map_err(|e| PublishError::Io {
            path: path.clone(),
            source: e,
        })?;
        Ok(path)
    }

    fn publish(&self, staged: &Path, relative_path: &str) -> Result<PublishedFile, PublishError> {
        let safe = Self::safe_relative(relative_path)?;
        let final_path = self.root.join(&safe);
        let bytes = atomic_publish(staged, &final_path)?;
        Ok(PublishedFile {
            relative_path: safe,
            absolute_path: final_path.to_string_lossy().into_owned(),
            bytes,
            uri: None,
        })
    }

    fn abort(&self, staged: &Path) {
        cleanup_partial(staged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_sink_stages_publishes_and_aborts() {
        let dir = tempfile::tempdir().unwrap();
        let sink = LocalFsSink::new(dir.path());
        let staged = sink.stage("1/a.avif").unwrap();
        std::fs::write(&staged, b"data").unwrap();
        assert!(staged.starts_with(dir.path().join(".shrink-staging")));

        let published = sink.publish(&staged, "1/a.avif").unwrap();
        assert_eq!(published.bytes, 4);
        assert_eq!(published.relative_path, "1/a.avif");
        assert_eq!(std::fs::read(dir.path().join("1/a.avif")).unwrap(), b"data");
        assert!(!staged.exists());

        let staged2 = sink.stage("b.avif").unwrap();
        sink.abort(&staged2);
        assert!(!staged2.exists());
    }

    #[test]
    fn local_sink_rejects_unsafe_paths_and_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let sink = LocalFsSink::new(dir.path());
        assert!(matches!(
            sink.stage("../../etc/passwd"),
            Err(PublishError::InvalidPath(_))
        ));
        let staged = sink.stage("x.avif").unwrap();
        std::fs::write(&staged, b"1").unwrap();
        sink.publish(&staged, "x.avif").unwrap();
        let staged2 = sink.stage("x.avif").unwrap();
        std::fs::write(&staged2, b"2").unwrap();
        assert!(matches!(
            sink.publish(&staged2, "x.avif"),
            Err(PublishError::TargetExists(_))
        ));
        assert_eq!(std::fs::read(dir.path().join("x.avif")).unwrap(), b"1");
    }
}
