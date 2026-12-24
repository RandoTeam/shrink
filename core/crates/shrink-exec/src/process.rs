//! Управляемый дочерний процесс.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use nix::sched::CpuSet;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use thiserror::Error;

const STDERR_TAIL_LINES: usize = 64;

#[derive(Debug, Error)]
pub enum ExecError {
    #[error("не удалось запустить процесс: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("ошибка сигнала процессу {pid}: {source}")]
    Signal {
        pid: i32,
        #[source]
        source: nix::Error,
    },
    #[error("ошибка ожидания процесса: {0}")]
    Wait(std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Running,
    Paused,
    Exited,
}

#[derive(Debug, Clone)]
pub struct ProcessOutcome {
    pub success: bool,
    pub code: Option<i32>,
    pub stderr_tail: String,
}

/// Дочерний процесс с каналами stdout/stderr и управлением паузой/отменой.
pub struct ManagedProcess {
    child: Child,
    pid: i32,
    stdout_rx: Receiver<String>,
    stderr_tail: Arc<Mutex<Vec<String>>>,
    handles: Vec<JoinHandle<()>>,
    state: ProcessState,
}

/// Команда для внешнего медиа-бинарника с `LD_LIBRARY_PATH`, включающим папку
/// программы: на Android `libffmpeg.so`/`libffprobe.so` лежат в nativeLibraryDir
/// рядом с `libc++_shared.so`, которую динамический линкер иначе не находит.
#[must_use]
pub fn program_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    if let Some(parent) = program.parent()
        && !parent.as_os_str().is_empty()
    {
        let mut paths = vec![parent.to_path_buf()];
        if let Some(existing) = std::env::var_os("LD_LIBRARY_PATH")
            && !existing.is_empty()
        {
            paths.extend(std::env::split_paths(&existing));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            command.env("LD_LIBRARY_PATH", joined);
        }
    }
    command
}

impl ManagedProcess {
    pub fn spawn(program: &Path, args: &[String]) -> Result<Self, ExecError> {
        let mut command = program_command(program);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;
        let pid = i32::try_from(child.id()).unwrap_or(i32::MAX);
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let (tx, rx) = mpsc::channel();
        let handles = Vec::new();
        let mut handles = handles;

        if let Some(stdout) = stdout {
            handles.push(thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            }));
        }
        let stderr_tail = Arc::new(Mutex::new(Vec::new()));
        if let Some(stderr) = stderr {
            let tail = Arc::clone(&stderr_tail);
            handles.push(thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut guard) = tail.lock() {
                        guard.push(line);
                        if guard.len() > STDERR_TAIL_LINES {
                            let excess = guard.len() - STDERR_TAIL_LINES;
                            guard.drain(..excess);
                        }
                    }
                }
            }));
        }

        Ok(Self {
            child,
            pid,
            stdout_rx: rx,
            stderr_tail,
            handles,
            state: ProcessState::Running,
        })
    }

    #[must_use]
    pub fn pid(&self) -> i32 {
        self.pid
    }

    #[must_use]
    pub fn state(&self) -> ProcessState {
        self.state
    }

    #[must_use]
    pub fn stdout(&self) -> &Receiver<String> {
        &self.stdout_rx
    }

    #[must_use]
    pub fn stderr_tail(&self) -> String {
        self.stderr_tail
            .lock()
            .map(|lines| lines.join("\n"))
            .unwrap_or_default()
    }

    fn signal(&self, signal: Signal) -> Result<(), ExecError> {
        kill(Pid::from_raw(self.pid), signal).map_err(|source| ExecError::Signal {
            pid: self.pid,
            source,
        })
    }

    /// Точная пауза: SIGSTOP замораживает процесс целиком (все потоки).
    pub fn pause(&mut self) -> Result<(), ExecError> {
        if self.state != ProcessState::Running {
            return Ok(());
        }
        self.signal(Signal::SIGSTOP)?;
        self.state = ProcessState::Paused;
        Ok(())
    }

    /// Продолжение с того же места: SIGCONT.
    pub fn resume(&mut self) -> Result<(), ExecError> {
        if self.state != ProcessState::Paused {
            return Ok(());
        }
        self.signal(Signal::SIGCONT)?;
        self.state = ProcessState::Running;
        Ok(())
    }

    /// Отмена: SIGKILL дочернему процессу (не группе/не чужим процессам).
    pub fn cancel(&mut self) -> Result<(), ExecError> {
        if self.state == ProcessState::Exited {
            return Ok(());
        }
        self.child.kill().map_err(ExecError::Wait)?;
        Ok(())
    }

    /// Проверяет, что процесс реально находится в состоянии `T` (stopped) в `/proc`.
    #[must_use]
    pub fn is_stopped_in_proc(&self) -> bool {
        proc_state(self.pid).is_some_and(|s| s == "T" || s == "t")
    }

    /// Ждёт перехода в stopped (для тестов и синхронизации паузы).
    #[must_use]
    pub fn wait_until_stopped(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self.is_stopped_in_proc() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Применяет CPU-affinity маску к собственному дочернему процессу.
    /// Возвращает `Ok(false)`, если ОС/SELinux запретила (без падения).
    pub fn apply_affinity(&self, cores: &[u32]) -> Result<bool, ExecError> {
        if cores.is_empty() {
            return Ok(false);
        }
        let mut set = CpuSet::new();
        for core in cores {
            let _ = set.set(*core as usize);
        }
        match nix::sched::sched_setaffinity(Pid::from_raw(self.pid), &set) {
            Ok(()) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    /// Ждёт завершения процесса и собирает потоки вывода.
    pub fn wait(&mut self) -> Result<ProcessOutcome, ExecError> {
        let status: ExitStatus = self.child.wait().map_err(ExecError::Wait)?;
        self.state = ProcessState::Exited;
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
        Ok(self.outcome_from(status))
    }

    fn outcome_from(&self, status: ExitStatus) -> ProcessOutcome {
        ProcessOutcome {
            success: status.success(),
            code: status.code(),
            stderr_tail: self.stderr_tail(),
        }
    }
}

impl Drop for ManagedProcess {
    fn drop(&mut self) {
        if self.state != ProcessState::Exited {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

/// Отправить SIGSTOP дочернему PID (только своим дочерним процессам; шаг 39.1).
pub fn pause_pid(pid: i32) -> Result<(), ExecError> {
    kill(Pid::from_raw(pid), Signal::SIGSTOP).map_err(|source| ExecError::Signal { pid, source })
}

/// Отправить SIGCONT дочернему PID.
pub fn resume_pid(pid: i32) -> Result<(), ExecError> {
    kill(Pid::from_raw(pid), Signal::SIGCONT).map_err(|source| ExecError::Signal { pid, source })
}

/// Принудительно завершить дочерний PID при отмене.
pub fn terminate_pid(pid: i32) -> Result<(), ExecError> {
    kill(Pid::from_raw(pid), Signal::SIGKILL).map_err(|source| ExecError::Signal { pid, source })
}

/// Находится ли процесс в состоянии остановки (`T`/`t` в `/proc/<pid>/stat`).
#[must_use]
pub fn is_pid_stopped(pid: i32) -> bool {
    proc_state(pid).is_some_and(|state| state == "T" || state == "t")
}

fn proc_state(pid: i32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_comm = stat.rsplit_once(')')?.1.trim_start();
    after_comm.split_whitespace().next().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn pause_freezes_and_resume_continues_sleep_process() {
        let program = Path::new("/usr/bin/sleep");
        if !program.exists() {
            return;
        }
        let mut p = ManagedProcess::spawn(program, &["30".to_owned()]).unwrap();
        assert_eq!(p.state(), ProcessState::Running);
        p.pause().unwrap();
        assert!(p.wait_until_stopped(Duration::from_secs(2)));
        assert_eq!(p.state(), ProcessState::Paused);
        // Повторная пауза/резюм идемпотентны.
        p.pause().unwrap();
        p.resume().unwrap();
        assert_eq!(p.state(), ProcessState::Running);
        let deadline = Instant::now() + Duration::from_secs(2);
        while p.is_stopped_in_proc() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!p.is_stopped_in_proc());
        p.cancel().unwrap();
        let outcome = p.wait().unwrap();
        assert!(!outcome.success);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn pause_resume_on_already_finished_is_noop_and_wait_reports_success() {
        let mut p = ManagedProcess::spawn(Path::new("/usr/bin/true"), &[]).unwrap();
        let outcome = p.wait().unwrap();
        assert!(outcome.success);
        assert_eq!(outcome.code, Some(0));
        assert_eq!(p.state(), ProcessState::Exited);
        p.pause().unwrap();
        p.resume().unwrap();
        p.cancel().unwrap();
        assert_eq!(p.state(), ProcessState::Exited);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn stdout_and_stderr_are_captured_without_deadlock() {
        let mut p = ManagedProcess::spawn(
            Path::new("/bin/sh"),
            &[
                "-c".to_owned(),
                "echo out1; echo err1 >&2; echo out2".to_owned(),
            ],
        )
        .unwrap();
        let mut lines = Vec::new();
        while let Ok(line) = p.stdout().recv_timeout(Duration::from_millis(200)) {
            lines.push(line);
            if lines.len() >= 2 {
                break;
            }
        }
        let outcome = p.wait().unwrap();
        assert!(outcome.success);
        assert_eq!(lines, vec!["out1", "out2"]);
        assert!(outcome.stderr_tail.contains("err1"));
    }

    #[test]
    fn invalid_program_returns_spawn_error() {
        let result = ManagedProcess::spawn(Path::new("/nonexistent/program"), &[]);
        match result {
            Err(ExecError::Spawn(_)) => {}
            Err(other) => panic!("ожидалась Spawn-ошибка, получено {other}"),
            Ok(_) => panic!("запуск несуществующей программы не должен успеть"),
        }
    }
}
