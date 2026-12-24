//! `shrink-pipeline` — задания, планирование, безопасная раскладка, публикация
//! и политика удаления исходников. Не зависит от Android: Android-специфика
//! подключается через `OutputSink`/FFI.

pub mod delete_policy;
pub mod flow;
pub mod job;
pub mod layout;
pub mod power;
pub mod progress;
pub mod publish;
pub mod scheduler;
pub mod sink;
pub mod soc;
pub mod thermal;

pub use delete_policy::{
    DeleteScope, DeletionMode, DeletionPlan, DeletionTarget, ItemOutcomeSummary, SkippedDeletion,
    plan_source_deletion,
};
pub use flow::{FlowLimit, PhotoFlowDecision, PhotoFlowInput, PhotoWorkerCost, compute_photo_flow};
pub use job::{JobCounts, JobErrorInfo, JobItem, JobManifest, JobState};
pub use layout::{
    FolderSummary, LayoutEntry, LayoutPlan, LayoutRequest, LayoutRule, OutputLayoutConfig,
    plan_layout,
};
pub use power::{PowerMode, threads_table};
pub use progress::{
    FeatureStatus, ItemState, JobPhase, PauseReason, ProgressEvent, ProgressThrottle,
};
pub use publish::{
    PublishError, atomic_publish, cleanup_partial, sanitize_relative_path, sanitize_segment,
    unique_relative_path,
};
pub use scheduler::{RunPolicy, Scheduler};
pub use sink::{LocalFsSink, OutputSink, PublishedFile};
pub use soc::{
    CoreTopology, LevelPlan, SocInfo, SocProfile, SocTuningProfile, SvtAv1Tuning, ThreadPlan,
    core_topology, detect_profile, svtav1_tuning, thread_plan, tuning_profile,
};
pub use thermal::{
    ThermalDecision, ThermalError, ThermalPolicy, auto_hysteresis, format_temperature,
};
