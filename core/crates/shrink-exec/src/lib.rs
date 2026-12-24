//! `shrink-exec` — управление дочерним медиа-процессом (FFmpeg): запуск без shell,
//! чтение прогресса/логов, точная пауза (`SIGSTOP`/`SIGCONT`), отмена и affinity.
//!
//! Только собственный дочерний процесс; чужие процессы не затрагиваются.

pub mod process;

pub use process::{
    ExecError, ManagedProcess, ProcessOutcome, ProcessState, is_pid_stopped, pause_pid,
    program_command, resume_pid, terminate_pid,
};
