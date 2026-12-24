//! Политика удаления исходников: по умолчанию ничего не удаляется; удаление —
//! только подтверждённых успехов с проверенными дополнениями и только по явному решению.

use serde::{Deserialize, Serialize};

use shrink_core::{FeatureId, MediaKind};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeletionMode {
    #[default]
    Keep,
    MoveToTrash,
    DeletePermanently,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteScope {
    #[default]
    All,
    Photos,
    Videos,
    Folders(Vec<String>),
}

/// Итог конвертации одного файла, необходимый для допуска к удалению исходника.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemOutcomeSummary {
    pub media_id: String,
    pub kind: MediaKind,
    pub folder: String,
    #[serde(default)]
    pub bucket: String,
    pub succeeded: bool,
    pub output_verified: bool,
    /// Post-probe подтвердил все дополнения, помеченные `Preserve`.
    pub preserved_features_verified: bool,
    #[serde(default)]
    pub removed_features: Vec<FeatureId>,
    /// Связанные файлы-компаньоны (Live Photo MOV и т.п.); удаляются только вместе
    /// с подтверждённым основным файлом.
    #[serde(default)]
    pub companions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletionTarget {
    pub media_id: String,
    pub kind: MediaKind,
    pub folder: String,
    pub companions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedDeletion {
    pub media_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletionPlan {
    pub mode: DeletionMode,
    pub scope: DeleteScope,
    pub confirmed_by_user: bool,
    pub eligible: Vec<DeletionTarget>,
    pub skipped: Vec<SkippedDeletion>,
    /// На Android для Trash/Delete нужен системный диалог подтверждения.
    pub requires_system_confirmation: bool,
}

fn normalize(s: &str) -> String {
    s.trim().replace('\\', "/").trim_matches('/').to_lowercase()
}

fn in_scope(scope: &DeleteScope, item: &ItemOutcomeSummary) -> bool {
    match scope {
        DeleteScope::All => true,
        DeleteScope::Photos => item.kind == MediaKind::Photo,
        DeleteScope::Videos => item.kind == MediaKind::Video,
        DeleteScope::Folders(folders) => {
            let full = normalize(&item.folder);
            let bucket = normalize(&item.bucket);
            folders.iter().any(|f| {
                let n = normalize(f);
                !n.is_empty() && (full == n || bucket == n || full.starts_with(&format!("{n}/")))
            })
        }
    }
}

/// Строит план удаления исходников. Никогда не помещает файл в `eligible`,
/// если он не успешен, результат не проверен, дополнения не подтверждены
/// или пользователь не дал явного подтверждения.
#[must_use]
pub fn plan_source_deletion(
    mode: DeletionMode,
    scope: &DeleteScope,
    confirmed_by_user: bool,
    items: &[ItemOutcomeSummary],
) -> DeletionPlan {
    let mut eligible = Vec::new();
    let mut skipped = Vec::new();
    let requires_system_confirmation = mode != DeletionMode::Keep;

    for item in items {
        let reason = if mode == DeletionMode::Keep {
            Some("Исходники сохраняются: режим удаления не выбран".to_owned())
        } else if !confirmed_by_user {
            Some("Требуется явное подтверждение пользователя".to_owned())
        } else if !in_scope(scope, item) {
            Some("Не входит в выбранную область удаления".to_owned())
        } else if !item.succeeded {
            Some("Конвертация не завершилась успехом".to_owned())
        } else if !item.output_verified {
            Some("Результат не прошёл проверку целостности".to_owned())
        } else if !item.preserved_features_verified {
            Some("Сохранение дополнений не подтверждено post-probe".to_owned())
        } else {
            None
        };
        match reason {
            Some(r) => skipped.push(SkippedDeletion {
                media_id: item.media_id.clone(),
                reason: r,
            }),
            None => eligible.push(DeletionTarget {
                media_id: item.media_id.clone(),
                kind: item.kind,
                folder: item.folder.clone(),
                companions: item.companions.clone(),
            }),
        }
    }

    DeletionPlan {
        mode,
        scope: scope.clone(),
        confirmed_by_user,
        eligible,
        skipped,
        requires_system_confirmation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(id: &str, kind: MediaKind, folder: &str) -> ItemOutcomeSummary {
        ItemOutcomeSummary {
            media_id: id.to_owned(),
            kind,
            folder: folder.to_owned(),
            bucket: folder.rsplit('/').next().unwrap_or(folder).to_owned(),
            succeeded: true,
            output_verified: true,
            preserved_features_verified: true,
            removed_features: Vec::new(),
            companions: Vec::new(),
        }
    }

    #[test]
    fn default_keep_deletes_nothing_even_if_confirmed() {
        let items = vec![ok("a", MediaKind::Photo, "Pictures/1")];
        let plan = plan_source_deletion(DeletionMode::Keep, &DeleteScope::All, true, &items);
        assert!(plan.eligible.is_empty());
        assert_eq!(plan.skipped.len(), 1);
        assert!(!plan.requires_system_confirmation);
        assert!(plan.skipped[0].reason.contains("сохраняются"));
    }

    #[test]
    fn requires_explicit_confirmation() {
        let items = vec![ok("a", MediaKind::Photo, "Pictures/1")];
        let plan =
            plan_source_deletion(DeletionMode::MoveToTrash, &DeleteScope::All, false, &items);
        assert!(plan.eligible.is_empty());
        assert!(plan.skipped[0].reason.contains("подтверждение"));
        assert!(plan.requires_system_confirmation);
    }

    #[test]
    fn skips_failed_unverified_and_unconfirmed_features() {
        let mut failed = ok("f", MediaKind::Photo, "Pictures");
        failed.succeeded = false;
        let mut unverified = ok("u", MediaKind::Photo, "Pictures");
        unverified.output_verified = false;
        let mut feature = ok("feat", MediaKind::Photo, "Pictures");
        feature.preserved_features_verified = false;
        let good = ok("good", MediaKind::Photo, "Pictures");
        let plan = plan_source_deletion(
            DeletionMode::DeletePermanently,
            &DeleteScope::All,
            true,
            &[failed, unverified, feature, good],
        );
        let ids: Vec<_> = plan.eligible.iter().map(|t| t.media_id.as_str()).collect();
        assert_eq!(ids, vec!["good"]);
        assert_eq!(plan.skipped.len(), 3);
        assert!(plan.requires_system_confirmation);
    }

    #[test]
    fn scope_filters_by_kind_and_folder() {
        let items = vec![
            ok("p1", MediaKind::Photo, "Pictures/1"),
            ok("p2", MediaKind::Photo, "Pictures/2"),
            ok("v1", MediaKind::Video, "Movies/1"),
        ];
        let photos = plan_source_deletion(
            DeletionMode::MoveToTrash,
            &DeleteScope::Photos,
            true,
            &items,
        );
        assert_eq!(photos.eligible.len(), 2);
        let videos = plan_source_deletion(
            DeletionMode::MoveToTrash,
            &DeleteScope::Videos,
            true,
            &items,
        );
        assert_eq!(videos.eligible.len(), 1);
        assert_eq!(videos.eligible[0].media_id, "v1");
        let folder = plan_source_deletion(
            DeletionMode::MoveToTrash,
            &DeleteScope::Folders(vec!["pictures/2/".to_owned()]),
            true,
            &items,
        );
        assert_eq!(folder.eligible.len(), 1);
        assert_eq!(folder.eligible[0].media_id, "p2");
    }

    #[test]
    fn companions_are_carried_with_eligible_target() {
        let mut item = ok("live", MediaKind::Photo, "Pictures/1");
        item.companions = vec!["content://media/live-mov".to_owned()];
        let plan =
            plan_source_deletion(DeletionMode::MoveToTrash, &DeleteScope::All, true, &[item]);
        assert_eq!(
            plan.eligible[0].companions,
            vec!["content://media/live-mov".to_owned()]
        );
    }

    #[test]
    fn removed_features_do_not_block_deletion_when_verified() {
        let mut item = ok("a", MediaKind::Photo, "Pictures");
        item.removed_features = vec![FeatureId::GpsLocation];
        let plan =
            plan_source_deletion(DeletionMode::MoveToTrash, &DeleteScope::All, true, &[item]);
        assert_eq!(plan.eligible.len(), 1);
    }
}
