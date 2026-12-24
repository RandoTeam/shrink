//! Задание конвертации, его элементы и манифест для истории.

use serde::{Deserialize, Serialize};

use shrink_core::MediaItem;

use crate::progress::{FeatureStatus, ItemState, PauseReason};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Paused,
    Completed,
    PartiallyCompleted,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobErrorInfo {
    pub code: String,
    pub message: String,
}

impl JobErrorInfo {
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobItem {
    pub media: MediaItem,
    pub relative_output_path: String,
    #[serde(default)]
    pub state: ItemState,
    /// Фаза, с которой элемент был поставлен на паузу (для точного продолжения).
    #[serde(default)]
    pub pre_pause_state: Option<ItemState>,
    #[serde(default)]
    pub pause_reason: Option<PauseReason>,
    #[serde(default)]
    pub error: Option<JobErrorInfo>,
    #[serde(default)]
    pub feature_statuses: Vec<FeatureStatus>,
    #[serde(default)]
    pub actual_bytes: Option<u64>,
    #[serde(default)]
    pub published_uri: Option<String>,
}

impl JobItem {
    #[must_use]
    pub fn new(media: MediaItem, relative_output_path: impl Into<String>) -> Self {
        Self {
            media,
            relative_output_path: relative_output_path.into(),
            state: ItemState::Pending,
            pre_pause_state: None,
            pause_reason: None,
            error: None,
            feature_statuses: Vec::new(),
            actual_bytes: None,
            published_uri: None,
        }
    }

    /// Допускать исходник к удалению можно только после успеха,
    /// проверки результата и подтверждения сохранённых дополнений.
    #[must_use]
    pub fn deletion_eligible(&self) -> bool {
        self.state == ItemState::Succeeded
            && self.error.is_none()
            && self
                .feature_statuses
                .iter()
                .filter(|s| s.outcome == shrink_core::FeatureOutcome::Preserved)
                .all(|s| s.detail.as_deref() != Some("unverified"))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobManifest {
    pub schema_version: u32,
    pub job_id: String,
    pub created_at_ms: i64,
    pub state: JobState,
    pub items: Vec<JobItem>,
    #[serde(default)]
    pub output_root: String,
    #[serde(default)]
    pub message: Option<String>,
    /// Пользовательская пауза (кнопка Pause / действие в уведомлении).
    #[serde(default)]
    pub user_paused: bool,
    /// Автоматическая температурная пауза (не снимает пользовательскую паузу).
    #[serde(default)]
    pub thermal_hold: bool,
    #[serde(default)]
    pub pause_reason: Option<PauseReason>,
}

impl JobManifest {
    #[must_use]
    pub fn new(job_id: impl Into<String>, created_at_ms: i64, items: Vec<JobItem>) -> Self {
        Self {
            schema_version: 1,
            job_id: job_id.into(),
            created_at_ms,
            state: JobState::Queued,
            items,
            output_root: String::new(),
            message: None,
            user_paused: false,
            thermal_hold: false,
            pause_reason: None,
        }
    }

    #[must_use]
    pub fn counts(&self) -> JobCounts {
        let mut c = JobCounts::default();
        for item in &self.items {
            c.total += 1;
            match item.state {
                ItemState::Succeeded => c.succeeded += 1,
                ItemState::Failed => c.failed += 1,
                ItemState::Cancelled => c.cancelled += 1,
                ItemState::Interrupted => c.interrupted += 1,
                ItemState::Paused => c.paused += 1,
                _ => c.pending += 1,
            }
        }
        c
    }

    pub fn start(&mut self) {
        if self.state == JobState::Queued {
            self.state = JobState::Running;
        }
    }

    pub fn begin_item(&mut self, index: usize, state: ItemState) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state.is_terminal() {
            return false;
        }
        item.state = state;
        item.error = None;
        true
    }

    pub fn complete_item(
        &mut self,
        index: usize,
        actual_bytes: u64,
        published_uri: Option<String>,
        feature_statuses: Vec<FeatureStatus>,
    ) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state.is_terminal() {
            return false;
        }
        item.state = ItemState::Succeeded;
        item.actual_bytes = Some(actual_bytes);
        item.published_uri = published_uri;
        item.feature_statuses = feature_statuses;
        item.error = None;
        true
    }

    pub fn fail_item(&mut self, index: usize, error: JobErrorInfo) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state.is_terminal() {
            return false;
        }
        item.state = ItemState::Failed;
        item.error = Some(error);
        true
    }

    pub fn cancel_item(&mut self, index: usize, reason: impl Into<String>) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state.is_terminal() {
            return false;
        }
        item.state = ItemState::Cancelled;
        item.error = Some(JobErrorInfo::new("cancelled", reason));
        true
    }

    /// Пауза активного элемента (пользовательская или температурная).
    pub fn pause_item(&mut self, index: usize, reason: PauseReason) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state.is_terminal() || item.state == ItemState::Paused {
            return false;
        }
        if !item.state.is_active() {
            // Pending ещё не стартовал — им управляет флаг очереди, а не пауза элемента.
            return false;
        }
        item.pre_pause_state = Some(item.state);
        item.state = ItemState::Paused;
        item.pause_reason = Some(reason);
        true
    }

    /// Точное продолжение элемента с прежней фазы (тот же процесс жив).
    pub fn resume_item(&mut self, index: usize) -> bool {
        let Some(item) = self.items.get_mut(index) else {
            return false;
        };
        if item.state != ItemState::Paused {
            return false;
        }
        item.state = item.pre_pause_state.unwrap_or(ItemState::Converting);
        item.pre_pause_state = None;
        item.pause_reason = None;
        item.error = None;
        true
    }

    fn resume_paused_items(&mut self) {
        for idx in 0..self.items.len() {
            if self.items[idx].state == ItemState::Paused {
                let _ = self.resume_item(idx);
            }
        }
    }

    fn pause_active_items(&mut self, reason: PauseReason) {
        for idx in 0..self.items.len() {
            let _ = self.pause_item(idx, reason);
        }
    }

    /// Пользовательская пауза: замораживает активные элементы и запрещает новые запуски.
    pub fn pause_user(&mut self) -> bool {
        if self.user_paused
            || matches!(
                self.state,
                JobState::Completed
                    | JobState::PartiallyCompleted
                    | JobState::Cancelled
                    | JobState::Failed
            )
        {
            return false;
        }
        self.user_paused = true;
        self.pause_reason = Some(PauseReason::User);
        self.state = JobState::Paused;
        self.pause_active_items(PauseReason::User);
        true
    }

    /// Пользовательское «Продолжить»: снимает только user-паузу.
    /// Если активна температурная пауза, элементы остаются замороженными.
    pub fn resume_user(&mut self) -> bool {
        if !self.user_paused
            || matches!(
                self.state,
                JobState::Completed
                    | JobState::PartiallyCompleted
                    | JobState::Cancelled
                    | JobState::Failed
            )
        {
            return false;
        }
        self.user_paused = false;
        if self.thermal_hold {
            self.pause_reason = Some(PauseReason::Thermal);
            self.state = JobState::Paused;
        } else {
            self.pause_reason = None;
            self.state = JobState::Running;
            self.resume_paused_items();
        }
        true
    }

    /// Температурная пауза/возобновление (не снимает пользовательскую паузу).
    pub fn set_thermal_hold(&mut self, hold: bool) -> bool {
        if matches!(
            self.state,
            JobState::Completed
                | JobState::PartiallyCompleted
                | JobState::Cancelled
                | JobState::Failed
        ) {
            return false;
        }
        if self.thermal_hold == hold {
            return false;
        }
        self.thermal_hold = hold;
        if hold {
            self.pause_reason = Some(PauseReason::Thermal);
            self.state = JobState::Paused;
            self.pause_active_items(PauseReason::Thermal);
        } else if self.user_paused {
            self.pause_reason = Some(PauseReason::User);
            self.state = JobState::Paused;
        } else {
            self.pause_reason = None;
            self.state = JobState::Running;
            self.resume_paused_items();
        }
        true
    }

    /// Можно ли сейчас диспетчеризовать новые элементы.
    #[must_use]
    pub fn can_dispatch(&self) -> bool {
        !self.user_paused
            && !self.thermal_hold
            && matches!(self.state, JobState::Queued | JobState::Running)
    }

    /// После смерти сервиса/перезагрузки: активные и стоящие на паузе элементы
    /// помечаются `Interrupted` (будут перезапущены с нуля), незапущенные остаются Pending.
    pub fn mark_interrupted(&mut self) {
        for item in &mut self.items {
            if item.state.is_active() || item.state == ItemState::Paused {
                item.state = ItemState::Interrupted;
                item.pre_pause_state = None;
                item.pause_reason = None;
                item.error = Some(JobErrorInfo::new(
                    "interrupted",
                    "Процесс был прерван; файл будет перезапущен с начала",
                ));
            }
        }
        self.user_paused = false;
        self.thermal_hold = false;
        self.pause_reason = None;
        self.state = JobState::Queued;
    }

    /// Отменяет все незавершённые элементы.
    pub fn cancel(&mut self) {
        for item in &mut self.items {
            if !item.state.is_terminal() {
                item.state = ItemState::Cancelled;
                item.error = Some(JobErrorInfo::new("cancelled", "Отменено пользователем"));
            }
        }
        self.user_paused = false;
        self.thermal_hold = false;
        self.pause_reason = None;
        self.state = JobState::Cancelled;
    }

    /// Финализирует задание по состояниям элементов.
    pub fn finalize(&mut self) -> JobState {
        let c = self.counts();
        self.state = if c.paused > 0 {
            JobState::Paused
        } else if c.pending > 0 {
            JobState::Running
        } else if c.succeeded == 0 && c.failed == 0 && c.cancelled > 0 && c.interrupted == 0 {
            JobState::Cancelled
        } else if c.failed == 0 && c.cancelled == 0 && c.interrupted == 0 && c.succeeded > 0 {
            JobState::Completed
        } else if c.succeeded > 0 {
            JobState::PartiallyCompleted
        } else if c.cancelled > 0 && c.failed == 0 && c.interrupted == 0 {
            JobState::Cancelled
        } else {
            JobState::Failed
        };
        self.state
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobCounts {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub interrupted: usize,
    pub paused: usize,
    pub pending: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use shrink_core::{FeatureId, FeatureOutcome, MediaKind};

    fn media(id: &str) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            uri: format!("content://media/{id}"),
            kind: MediaKind::Photo,
            display_name: format!("{id}.jpg"),
            folder: "Pictures/1".to_owned(),
            bucket: "1".to_owned(),
            capture_date_ms: 0,
            date_added_ms: 0,
            size_bytes: 1000,
            width: 10,
            height: 10,
            duration_ms: 0,
            mime: "image/jpeg".to_owned(),
            format: "jpg".to_owned(),
            root_folder: Some("Pictures".to_owned()),
            companion_uris: Vec::new(),
            features: Vec::new(),
        }
    }

    #[test]
    fn lifecycle_success_failure_cancel_and_counts() {
        let mut m = JobManifest::new(
            "job-1",
            100,
            vec![
                JobItem::new(media("a"), "1/a.avif"),
                JobItem::new(media("b"), "1/b.avif"),
            ],
        );
        m.start();
        assert_eq!(m.state, JobState::Running);
        assert!(m.begin_item(0, ItemState::Converting));
        assert!(m.complete_item(0, 5000, Some("content://out/a".to_owned()), Vec::new()));
        assert!(m.begin_item(1, ItemState::Converting));
        assert!(m.fail_item(1, JobErrorInfo::new("engine", "boom")));
        assert_eq!(m.counts().succeeded, 1);
        assert_eq!(m.counts().failed, 1);
        assert_eq!(m.finalize(), JobState::PartiallyCompleted);
        // Повторные переходы терминальных элементов запрещены.
        assert!(!m.fail_item(0, JobErrorInfo::new("x", "y")));
    }

    #[test]
    fn cancel_marks_pending_and_finalizes_cancelled() {
        let mut m = JobManifest::new("j", 0, vec![JobItem::new(media("a"), "a.avif")]);
        m.cancel();
        assert_eq!(m.state, JobState::Cancelled);
        assert_eq!(m.counts().cancelled, 1);
        assert_eq!(m.items[0].state, ItemState::Cancelled);
    }

    #[test]
    fn partial_completion_is_terminal_for_pause_and_thermal_hold() {
        let mut m = JobManifest::new(
            "j",
            0,
            vec![
                JobItem::new(media("a"), "a.avif"),
                JobItem::new(media("b"), "b.avif"),
            ],
        );
        m.start();
        assert!(m.begin_item(0, ItemState::Converting));
        assert!(m.complete_item(0, 10, None, Vec::new()));
        assert!(m.begin_item(1, ItemState::Converting));
        assert!(m.fail_item(1, JobErrorInfo::new("engine", "boom")));
        assert_eq!(m.finalize(), JobState::PartiallyCompleted);
        // Частично завершённое задание — терминальное: пауза/термо-флаг его не меняют.
        assert!(!m.pause_user());
        assert!(!m.set_thermal_hold(true));
        assert!(!m.resume_user());
        assert!(!m.set_thermal_hold(false));
        assert_eq!(m.state, JobState::PartiallyCompleted);
        assert!(!m.user_paused);
        assert!(!m.thermal_hold);
    }

    #[test]
    fn deletion_requires_success_and_verified_features() {
        let mut item = JobItem::new(media("a"), "a.avif");
        assert!(!item.deletion_eligible());
        item.state = ItemState::Succeeded;
        assert!(item.deletion_eligible());
        item.feature_statuses = vec![FeatureStatus {
            feature: FeatureId::UltraHdrGainmap,
            outcome: FeatureOutcome::Preserved,
            detail: Some("unverified".to_owned()),
        }];
        assert!(!item.deletion_eligible());
        item.feature_statuses[0].detail = Some("verified".to_owned());
        assert!(item.deletion_eligible());
        item.error = Some(JobErrorInfo::new("verification", "bad"));
        assert!(!item.deletion_eligible());
    }

    #[test]
    fn missed_indices_do_not_panic() {
        let mut m = JobManifest::new("j", 0, Vec::new());
        assert!(!m.begin_item(5, ItemState::Converting));
        assert!(!m.fail_item(5, JobErrorInfo::new("x", "y")));
        assert!(!m.cancel_item(5, "x"));
        assert_eq!(m.finalize(), JobState::Failed);
    }

    #[test]
    fn user_pause_freezes_active_and_resume_continues_same_phase() {
        let mut m = JobManifest::new(
            "j",
            0,
            vec![
                JobItem::new(media("a"), "a.avif"),
                JobItem::new(media("b"), "b.avif"),
            ],
        );
        m.start();
        m.begin_item(0, ItemState::Converting);
        m.begin_item(1, ItemState::Pending);
        assert!(m.pause_user());
        assert!(m.user_paused);
        assert_eq!(m.state, JobState::Paused);
        assert_eq!(m.items[0].state, ItemState::Paused);
        assert_eq!(m.items[0].pre_pause_state, Some(ItemState::Converting));
        assert_eq!(m.items[0].pause_reason, Some(PauseReason::User));
        assert_eq!(m.items[1].state, ItemState::Pending);
        assert!(!m.can_dispatch());
        // Повторная пауза/возобновление не ломают состояние.
        assert!(!m.pause_user());
        assert!(m.resume_user());
        assert!(!m.user_paused);
        assert_eq!(m.state, JobState::Running);
        assert_eq!(m.items[0].state, ItemState::Converting);
        assert_eq!(m.items[0].pre_pause_state, None);
        assert!(m.can_dispatch());
        assert!(!m.resume_user());
    }

    #[test]
    fn thermal_hold_does_not_clear_user_pause_and_vice_versa() {
        let mut m = JobManifest::new("j", 0, vec![JobItem::new(media("a"), "a.avif")]);
        m.start();
        m.begin_item(0, ItemState::Converting);
        assert!(m.pause_user());
        assert!(m.set_thermal_hold(true));
        // Пользователь нажал Продолжить, но батарея горячая — остаёмся на паузе.
        assert!(m.resume_user());
        assert!(!m.user_paused);
        assert!(m.thermal_hold);
        assert_eq!(m.state, JobState::Paused);
        assert_eq!(m.items[0].state, ItemState::Paused);
        assert_eq!(m.pause_reason, Some(PauseReason::Thermal));
        // Остыло — возобновляем автоматически (пользовательской паузы нет).
        assert!(m.set_thermal_hold(false));
        assert_eq!(m.state, JobState::Running);
        assert_eq!(m.items[0].state, ItemState::Converting);
        assert!(m.can_dispatch());

        // Обратный порядок: температурная пауза идёт, пользователь жмёт Play — остаётся пауза.
        let mut m2 = JobManifest::new("j2", 0, vec![JobItem::new(media("a"), "a.avif")]);
        m2.start();
        m2.begin_item(0, ItemState::Converting);
        m2.set_thermal_hold(true);
        assert!(!m2.can_dispatch());
        assert!(m2.set_thermal_hold(false));
        assert_eq!(m2.state, JobState::Running);
        assert!(m2.can_dispatch());
    }

    #[test]
    fn cancel_clears_pause_flags_and_marks_cancelled() {
        let mut m = JobManifest::new("j", 0, vec![JobItem::new(media("a"), "a.avif")]);
        m.start();
        m.begin_item(0, ItemState::Converting);
        m.pause_user();
        m.cancel();
        assert_eq!(m.state, JobState::Cancelled);
        assert!(!m.user_paused);
        assert!(!m.thermal_hold);
        assert_eq!(m.items[0].state, ItemState::Cancelled);
    }

    #[test]
    fn mark_interrupted_restarts_active_and_paused_but_keeps_pending_and_succeeded() {
        let mut m = JobManifest::new(
            "j",
            0,
            vec![
                JobItem::new(media("a"), "a.avif"),
                JobItem::new(media("b"), "b.avif"),
                JobItem::new(media("c"), "c.avif"),
                JobItem::new(media("d"), "d.avif"),
            ],
        );
        m.start();
        m.begin_item(0, ItemState::Converting);
        m.complete_item(0, 10, None, Vec::new());
        m.begin_item(1, ItemState::Verifying);
        m.begin_item(2, ItemState::Converting);
        m.pause_user(); // b,c -> Paused; d pending
        m.mark_interrupted();
        assert_eq!(m.state, JobState::Queued);
        assert!(!m.user_paused && !m.thermal_hold);
        assert_eq!(m.items[0].state, ItemState::Succeeded);
        assert_eq!(m.items[1].state, ItemState::Interrupted);
        assert_eq!(m.items[2].state, ItemState::Interrupted);
        assert_eq!(m.items[3].state, ItemState::Pending);
        assert_eq!(m.counts().interrupted, 2);
        assert_eq!(m.counts().pending, 1);
        assert!(
            m.items[1]
                .error
                .as_ref()
                .is_some_and(|e| e.code == "interrupted")
        );
    }

    #[test]
    fn manifest_serializes_roundtrip() {
        let m = JobManifest::new("j", 1, vec![JobItem::new(media("a"), "1/a.avif")]);
        let text = serde_json::to_string(&m).unwrap();
        let back: JobManifest = serde_json::from_str(&text).unwrap();
        assert_eq!(m, back);
    }
}
