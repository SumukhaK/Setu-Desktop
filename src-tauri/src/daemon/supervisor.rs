//! The supervisor task: spawn / attach / auth / restart-with-backoff / stop.

use std::io::{BufRead, BufReader};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};

use super::config::DaemonConfig;
use super::ready_line::parse;
use super::workspace::{
    read_attach_record, remove_attach_record, write_attach_record, AttachRecord, Workspace,
};
use crate::process::{can_stop_program, hide_console, stop_program};
use crate::rpc::{Notification, RpcClient, SetuError};

/// Consecutive failed attempts before the supervisor gives up.
const MAX_CONSECUTIVE_FAILURES: u32 = 5;

/// How long a stopped leftover daemon gets to close its connection.
const LEFTOVER_STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// How the supervisor behaves: timeouts and backoff. Tests pass small values.
#[derive(Clone)]
pub struct SupervisorOptions {
    pub ready_timeout: Duration,
    pub backoff_base: Duration,
    pub backoff_max: Duration,
}

impl Default for SupervisorOptions {
    fn default() -> Self {
        Self {
            ready_timeout: Duration::from_secs(10),
            backoff_base: Duration::from_millis(500),
            backoff_max: Duration::from_secs(30),
        }
    }
}

/// Published supervisor state. `generation` increases on every new `Ready`;
/// DT-03 re-lists sessions when it changes (P18).
#[derive(Clone)]
pub enum DaemonState {
    Starting,
    Ready {
        client: RpcClient,
        listen: SocketAddr,
        generation: u64,
        pid: u32,
        attached: bool,
    },
    Restarting {
        attempt: u32,
        retry_in: Duration,
    },
    Failed {
        reason: String,
    },
    Stopped,
}

/// A handle to one running supervisor. Clone freely; every clone can
/// subscribe, restart and stop.
#[derive(Clone)]
pub struct Supervisor {
    shared: Arc<SupervisorShared>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RestartOutcome {
    Restarting,
    NotOwned,
}

/// Messages from a handle to the running task.
enum Control {
    Stop,
    Restart(Box<DaemonConfig>),
}

struct SupervisorShared {
    state_tx: Arc<watch::Sender<DaemonState>>,
    control: std::sync::Mutex<Option<mpsc::Sender<Control>>>,
    task: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    state_dir: PathBuf,
    daemon_path: PathBuf,
    options: SupervisorOptions,
    next_generation: Arc<AtomicU64>,
}

impl Supervisor {
    /// Start supervising a workspace. Returns immediately; the work runs on
    /// a spawned task. Must be called inside a tokio runtime.
    pub fn start(
        workspace: Workspace,
        app_data: PathBuf,
        config: DaemonConfig,
        options: SupervisorOptions,
    ) -> Supervisor {
        let state_dir = workspace.state_dir(&app_data);
        let state_tx = Arc::new(watch::Sender::new(DaemonState::Starting));
        let (control_tx, control_rx) = mpsc::channel(1);
        let next_generation = Arc::new(AtomicU64::new(1));
        let daemon_path = config.daemon_path.clone();
        let task = tokio::spawn(run(
            state_dir.clone(),
            config,
            options.clone(),
            Arc::clone(&state_tx),
            control_rx,
            Arc::clone(&next_generation),
        ));
        Supervisor {
            shared: Arc::new(SupervisorShared {
                state_tx,
                control: std::sync::Mutex::new(Some(control_tx)),
                task: tokio::sync::Mutex::new(Some(task)),
                state_dir,
                daemon_path,
                options,
                next_generation,
            }),
        }
    }

    /// Observe the supervisor state.
    pub fn subscribe(&self) -> watch::Receiver<DaemonState> {
        self.shared.state_tx.subscribe()
    }

    /// Whether this supervisor may stop the running daemon: one it spawned, or
    /// one that an earlier run of the app left behind (BF-09). Only the app
    /// writes attach records, so the recorded pid counts as ours once it proves
    /// to run the daemon program. Any other daemon is left alone.
    pub fn can_stop(&self) -> bool {
        match &*self.shared.state_tx.subscribe().borrow() {
            DaemonState::Ready {
                attached: true,
                pid,
                ..
            } => can_stop_program(*pid, &self.shared.daemon_path),
            _ => true,
        }
    }

    /// Restart with a new config if this supervisor may stop the daemon.
    pub async fn restart_with(&self, config: DaemonConfig) -> RestartOutcome {
        if !self.can_stop() {
            return RestartOutcome::NotOwned;
        }

        let mut task = self.shared.task.lock().await;
        let running = task.as_ref().is_some_and(|handle| !handle.is_finished());
        if running {
            let sender = self
                .shared
                .control
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(sender) = sender {
                drop(task);
                if sender
                    .send(Control::Restart(Box::new(config.clone())))
                    .await
                    .is_ok()
                {
                    return RestartOutcome::Restarting;
                }
                task = self.shared.task.lock().await;
            }
        }
        if let Some(handle) = task.take() {
            let _ = handle.await;
        }
        let (control_tx, control_rx) = mpsc::channel(1);
        *self
            .shared
            .control
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(control_tx);
        let handle = tokio::spawn(run(
            self.shared.state_dir.clone(),
            config,
            self.shared.options.clone(),
            Arc::clone(&self.shared.state_tx),
            control_rx,
            Arc::clone(&self.shared.next_generation),
        ));
        *task = Some(handle);
        RestartOutcome::Restarting
    }

    /// Stop: kill the spawned child or a leftover daemon and wait for it, or
    /// drop the client of a daemon that isn't ours; remove the attach record
    /// only when the daemon was stopped; publish `Stopped`. Dropping a `Supervisor` without
    /// `stop()` never kills the daemon (P17).
    pub async fn stop(&self) {
        let sender = self
            .shared
            .control
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(sender) = sender {
            let _ = sender.try_send(Control::Stop);
        }
        let task = self.shared.task.lock().await.take();
        if let Some(task) = task {
            let _ = task.await;
        }
    }
}

/// Backoff before retry `attempt` (1-based): `min(base * 2^(attempt-1), max)`.
fn restart_delay(attempt: u32, base: Duration, max: Duration) -> Duration {
    let mut delay = base;
    for _ in 1..attempt {
        delay = delay.saturating_mul(2);
    }
    delay.min(max)
}

/// A future that resolves only when a real control message arrives. A
/// dropped control sender — the `Supervisor` handle was dropped without
/// `stop()` — must never stop the daemon (P17).
async fn control_signal(control_rx: &mut mpsc::Receiver<Control>) -> Control {
    loop {
        match control_rx.recv().await {
            Some(control) => return control,
            None => std::future::pending::<()>().await,
        }
    }
}

/// One running daemon connection: a child we spawned or an attached
/// foreign daemon. The notification channel is the liveness probe.
enum Running {
    Spawned {
        child: Child,
        client: RpcClient,
        listen: SocketAddr,
        notifications: mpsc::UnboundedReceiver<Notification>,
        pid: u32,
    },
    Attached {
        client: RpcClient,
        listen: SocketAddr,
        notifications: mpsc::UnboundedReceiver<Notification>,
        pid: u32,
    },
}

/// Attach to the recorded daemon if it authenticates, else spawn one.
async fn start_once(
    state_dir: &Path,
    config: &DaemonConfig,
    options: &SupervisorOptions,
) -> Result<Running, String> {
    if let Some(record) =
        read_attach_record(state_dir).filter(|record| record.listen.ip().is_loopback())
    {
        // A record pointing outside loopback is treated as stale: the
        // daemon token must never be sent to a non-loopback address.
        if let Some(token) = read_token(&state_dir.join("daemon.token")) {
            let attach = async {
                let (client, notifications) = RpcClient::connect(record.listen).await.ok()?;
                client.auth(&token).await.ok()?;
                Some(Running::Attached {
                    client,
                    listen: record.listen,
                    notifications,
                    pid: record.pid,
                })
            };
            if let Ok(Some(running)) = tokio::time::timeout(options.ready_timeout, attach).await {
                return Ok(running);
            }
        }
        // The record exists but is not usable: fall through and spawn.
    }
    spawn_once(state_dir, config, options).await
}

fn read_token(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty())
}

/// Connect to a loopback daemon and authenticate with `<state_dir>/daemon.token`.
///
/// A non-loopback address and a missing or empty token both return
/// `Unauthorized` without contacting the address (AD-10). The token never
/// leaves `daemon/`.
pub async fn connect_authenticated(
    listen: SocketAddr,
    state_dir: &Path,
) -> Result<(RpcClient, mpsc::UnboundedReceiver<Notification>), SetuError> {
    if !listen.ip().is_loopback() {
        return Err(SetuError::Unauthorized);
    }
    let token = read_token(&state_dir.join("daemon.token")).ok_or(SetuError::Unauthorized)?;
    let (client, notifications) = RpcClient::connect(listen).await?;
    client.auth(&token).await?;
    Ok((client, notifications))
}

/// Spawn the daemon, await and validate the ready line, authenticate, and
/// write the attach record. Every failure path after spawn kills and waits
/// for the child.
async fn spawn_once(
    state_dir: &Path,
    config: &DaemonConfig,
    options: &SupervisorOptions,
) -> Result<Running, String> {
    std::fs::create_dir_all(state_dir)
        .map_err(|error| format!("failed to create the state dir: {error}"))?;
    let mut command = Command::new(&config.daemon_path);
    command.args(config.to_args(state_dir));
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("failed to spawn the daemon executable: {error}"))?;
    let stdout = child.stdout.take().expect("stdout is piped");

    let (line_tx, line_rx) = oneshot::channel::<String>();
    drain_stdout(stdout, line_tx);

    let line = match tokio::time::timeout(options.ready_timeout, line_rx).await {
        Ok(Ok(line)) if !line.trim().is_empty() => line,
        Ok(_) => {
            return Err(kill_child(
                child,
                "daemon exited before printing daemon_ready".to_owned(),
            ))
        }
        Err(_) => {
            let reason = format!(
                "daemon did not print daemon_ready within {:?}",
                options.ready_timeout
            );
            return Err(kill_child(child, reason));
        }
    };
    let ready = match parse(line.trim()) {
        Ok(ready) => ready,
        Err(_) => {
            return Err(kill_child(
                child,
                "daemon printed an invalid daemon_ready line".to_owned(),
            ))
        }
    };

    let connected = tokio::time::timeout(options.ready_timeout, async {
        let token = read_token(&ready.token_file)
            .ok_or_else(|| "the token file is missing or empty".to_owned())?;
        let (client, notifications) = RpcClient::connect(ready.listen)
            .await
            .map_err(|error| format!("connect failed: {error}"))?;
        client
            .auth(&token)
            .await
            .map_err(|error| format!("auth failed: {error}"))?;
        Ok::<_, String>((client, notifications))
    })
    .await;
    let (client, notifications) = match connected {
        Ok(Ok(connected)) => connected,
        Ok(Err(reason)) => return Err(kill_child(child, reason)),
        Err(_) => {
            return Err(kill_child(
                child,
                "connecting or authenticating timed out".to_owned(),
            ))
        }
    };

    let record = AttachRecord {
        listen: ready.listen,
        pid: ready.pid,
        version: ready.version,
    };
    match write_attach_record(state_dir, &record) {
        Ok(()) => {}
        // A live child must not be leaked: every failure path after spawn
        // kills and waits.
        Err(error) => {
            return Err(kill_child(
                child,
                format!("failed to write the attach record: {error}"),
            ))
        }
    };
    Ok(Running::Spawned {
        child,
        client,
        listen: ready.listen,
        notifications,
        pid: ready.pid,
    })
}

/// Kill the child and wait for it to exit; both return promptly once it is
/// killed.
fn kill_child(mut child: Child, reason: String) -> String {
    let _ = child.kill();
    let _ = child.wait();
    reason
}

/// Drain the daemon's stdout on its own OS thread: the first line is sent
/// to `first_line`, everything after it is discarded until EOF.
///
/// A dedicated thread — not a tokio task — keeps the pipe read off tokio's
/// blocking pool: on Windows a pending pool read of a live daemon's pipe
/// would make the runtime's shutdown wait forever, and the daemon must
/// outlive the runtime (P17).
fn drain_stdout(stdout: std::process::ChildStdout, first_line: oneshot::Sender<String>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = first_line.send(line);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
    });
}

enum SuperviseOutcome {
    Stopped,
    Restart(Box<DaemonConfig>),
    Exited(String),
}

/// Wait for the daemon to go away (EOF on the connection) or a control
/// message. Stop kills and reaps an owned child; restart does the same, then
/// asks the task loop to start again with the new config.
async fn supervise(
    child: &mut Option<Child>,
    pid: u32,
    daemon_path: &Path,
    notifications: &mut mpsc::UnboundedReceiver<Notification>,
    control_rx: &mut mpsc::Receiver<Control>,
    state_tx: &watch::Sender<DaemonState>,
    state_dir: &Path,
) -> SuperviseOutcome {
    tokio::select! {
        control = control_signal(control_rx) => {
            let stopped = match child.take() {
                Some(mut child) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    true
                }
                // The closed connection proves that the pid was this daemon.
                None => {
                    stop_program(pid, daemon_path)
                        && tokio::time::timeout(
                            LEFTOVER_STOP_TIMEOUT,
                            connection_end(notifications),
                        )
                        .await
                        .is_ok()
                }
            };
            if stopped {
                remove_attach_record(state_dir);
            }
            match control {
                Control::Stop => {
                    let _ = state_tx.send_replace(DaemonState::Stopped);
                    SuperviseOutcome::Stopped
                }
                Control::Restart(config) => {
                    let _ = state_tx.send_replace(DaemonState::Starting);
                    SuperviseOutcome::Restart(config)
                }
            }
        }
        _ = connection_end(notifications) => {
            let reason = match child.take() {
                Some(mut child) => {
                    // Reap off the runtime thread; it completes as soon as
                    // the exited process is collected.
                    let outcome = tokio::task::spawn_blocking(move || child.wait()).await;
                    match outcome {
                        Ok(Ok(status)) => format!("daemon exited unexpectedly ({status})"),
                        Ok(Err(error)) => format!("daemon exited unexpectedly ({error})"),
                        Err(_) => {
                            "daemon exited unexpectedly (the reaper task failed)".to_owned()
                        }
                    }
                }
                None => "attached daemon connection closed".to_owned(),
            };
            SuperviseOutcome::Exited(reason)
        }
    }
}

/// Resolves when the daemon's notification channel ends; notifications
/// themselves are ignored (DT-03 owns them).
async fn connection_end(notifications: &mut mpsc::UnboundedReceiver<Notification>) {
    loop {
        match notifications.recv().await {
            Some(_) => continue,
            None => return,
        }
    }
}

async fn run(
    state_dir: PathBuf,
    mut config: DaemonConfig,
    options: SupervisorOptions,
    state_tx: Arc<watch::Sender<DaemonState>>,
    mut control_rx: mpsc::Receiver<Control>,
    next_generation: Arc<AtomicU64>,
) {
    let mut attempt: u32 = 0; // consecutive failures so far
    let mut owns_record = false;
    let mut reason = String::from("the daemon never became ready");
    loop {
        if attempt >= MAX_CONSECUTIVE_FAILURES {
            let _ = state_tx.send_replace(DaemonState::Failed { reason });
            return;
        }
        if attempt > 0 {
            let retry_in = restart_delay(attempt, options.backoff_base, options.backoff_max);
            let _ = state_tx.send_replace(DaemonState::Restarting { attempt, retry_in });
            let mut restarted = false;
            tokio::select! {
                control = control_signal(&mut control_rx) => match control {
                    Control::Stop => {
                        if owns_record {
                            remove_attach_record(&state_dir);
                        }
                        let _ = state_tx.send_replace(DaemonState::Stopped);
                        return;
                    }
                    Control::Restart(next) => {
                        config = *next;
                        attempt = 0;
                        restarted = true;
                    }
                },
                _ = tokio::time::sleep(retry_in) => {}
            }
            if restarted {
                let _ = state_tx.send_replace(DaemonState::Starting);
                continue;
            }
        }
        match start_once(&state_dir, &config, &options).await {
            Ok(running) => {
                let (client, listen, mut notifications, pid, attached, mut child) = match running {
                    Running::Spawned {
                        child,
                        client,
                        listen,
                        notifications,
                        pid,
                    } => (client, listen, notifications, pid, false, Some(child)),
                    Running::Attached {
                        client,
                        listen,
                        notifications,
                        pid,
                    } => (client, listen, notifications, pid, true, None),
                };
                owns_record = !attached;
                let generation = next_generation.fetch_add(1, Ordering::SeqCst);
                let _ = state_tx.send_replace(DaemonState::Ready {
                    client,
                    listen,
                    generation,
                    pid,
                    attached,
                });
                // attempt resets on a Ready: the next exit or failure counts
                // as attempt 1 again.
                match supervise(
                    &mut child,
                    pid,
                    &config.daemon_path,
                    &mut notifications,
                    &mut control_rx,
                    &state_tx,
                    &state_dir,
                )
                .await
                {
                    SuperviseOutcome::Stopped => return,
                    SuperviseOutcome::Restart(next) => {
                        config = *next;
                        attempt = 0;
                    }
                    SuperviseOutcome::Exited(exit_reason) => {
                        attempt = 1;
                        reason = exit_reason;
                    }
                }
            }
            Err(failure_reason) => {
                reason = failure_reason;
                attempt += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_delay_doubles_and_caps_at_max() {
        let base = Duration::from_millis(500);
        let max = Duration::from_secs(30);
        assert_eq!(restart_delay(1, base, max), Duration::from_millis(500));
        assert_eq!(restart_delay(2, base, max), Duration::from_secs(1));
        assert_eq!(restart_delay(3, base, max), Duration::from_secs(2));
        assert_eq!(restart_delay(6, base, max), Duration::from_secs(16));
        assert_eq!(restart_delay(7, base, max), max);
        assert_eq!(restart_delay(50, base, max), max);
    }
}
