//! События и состояния прогресса конвертации.

use serde::{Deserialize, Serialize};

use shrink_core::{FeatureId, FeatureOutcome};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    #[default]
    Pending,
    Analyzing,
    Converting,
    Verifying,
    Publishing,
    Paused,
    Succeeded,
    Failed,
    Cancelled,
    Interrupted,
}

impl ItemState {
    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::Interrupted
        )
    }

    #[must_use]
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Analyzing | Self::Converting | Self::Verifying | Self::Publishing
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    User,
    Thermal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobPhase {
    Analyzing,
    Converting,
    Verifying,
    Publishing,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureStatus {
    pub feature: FeatureId,
    pub outcome: FeatureOutcome,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub job_id: String,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub state: Option<ItemState>,
    #[serde(default)]
    pub phase: Option<JobPhase>,
    /// 0.0..=1.0 (для текущего файла или задания — зависит от события).
    pub progress: f32,
    #[serde(default)]
    pub bytes_written: u64,
    #[serde(default)]
    pub fps: Option<f32>,
    #[serde(default)]
    pub eta_ms: Option<u64>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub feature_statuses: Vec<FeatureStatus>,
}

impl ProgressEvent {
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.progress = if self.progress.is_finite() {
            self.progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }
}

/// Троттлинг событий прогресса: не чаще одного раза в `min_interval_ms`,
/// при этом события смены состояния/фазы и завершающие пропускаются всегда.
#[derive(Debug, Clone)]
pub struct ProgressThrottle {
    min_interval_ms: u64,
    last_emit_ms: Option<u64>,
}

impl ProgressThrottle {
    #[must_use]
    pub fn new(min_interval_ms: u64) -> Self {
        Self {
            min_interval_ms,
            last_emit_ms: None,
        }
    }

    /// Возвращает `true`, если событие пора отправить.
    pub fn should_emit(&mut self, now_ms: u64, priority: bool) -> bool {
        if priority
            || self
                .last_emit_ms
                .is_none_or(|last| now_ms.saturating_sub(last) >= self.min_interval_ms)
        {
            self.last_emit_ms = Some(now_ms);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_limits_regular_events_but_always_passes_priority() {
        let mut t = ProgressThrottle::new(100);
        assert!(t.should_emit(0, false));
        assert!(!t.should_emit(50, false));
        assert!(t.should_emit(90, true));
        assert!(!t.should_emit(150, false));
        assert!(t.should_emit(190, false));
    }

    #[test]
    fn progress_is_clamped() {
        let mut e = ProgressEvent {
            job_id: "j".to_owned(),
            item_id: None,
            state: None,
            phase: None,
            progress: 5.0,
            bytes_written: 0,
            fps: None,
            eta_ms: None,
            message: None,
            feature_statuses: Vec::new(),
        };
        e = e.normalized();
        assert_eq!(e.progress, 1.0);
        e.progress = f32::NAN;
        assert_eq!(e.normalized().progress, 0.0);
    }

    #[test]
    fn item_terminal_states() {
        assert!(!ItemState::Converting.is_terminal());
        assert!(!ItemState::Paused.is_terminal());
        assert!(ItemState::Succeeded.is_terminal());
        assert!(ItemState::Failed.is_terminal());
        assert!(ItemState::Cancelled.is_terminal());
        assert!(ItemState::Interrupted.is_terminal());
        assert!(ItemState::Converting.is_active());
        assert!(!ItemState::Paused.is_active());
    }
}
