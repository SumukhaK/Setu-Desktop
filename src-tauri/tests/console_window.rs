//! BF-03: the daemon and adb never open a console window on Windows.
//!
//! One test in its own binary, because it replaces the process's console and
//! sets process-global environment variables.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use setu_desktop::adb::adb_connect;
use setu_desktop::daemon::{DaemonConfig, DaemonState, Supervisor, SupervisorOptions, Workspace};
use tokio::time::timeout;

#[link(name = "kernel32")]
extern "system" {
    fn AllocConsole() -> i32;
    fn FreeConsole() -> i32;
}

fn fake_adb() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-adb"))
}

fn take_report(path: &Path) -> String {
    let report = std::fs::read_to_string(path).expect("the fake reported its console");
    std::fs::remove_file(path).expect("remove the report");
    report
}

#[tokio::test]
async fn the_daemon_and_adb_have_no_console_window() {
    let dir = tempfile::tempdir().expect("temp dir");
    let report = dir.path().join("console.txt");
    std::env::set_var("FAKE_CONSOLE_FILE", &report);

    // A CI runner may already have a console without a window. Take a fresh one,
    // so a child started with no flags does see a window.
    // SAFETY: both calls take no arguments; this binary runs a single test.
    unsafe {
        FreeConsole();
        assert_ne!(AllocConsole(), 0, "a fresh console");
    }

    // Control: without the flag the same fake sees a window.
    let status = Command::new(fake_adb())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("run fake adb");
    assert!(status.success());
    assert_eq!(take_report(&report), "window");

    adb_connect(&fake_adb(), "127.0.0.1:41377", Duration::from_secs(5)).await;
    assert_eq!(take_report(&report), "none");

    let supervisor = Supervisor::start(
        Workspace::Solo,
        dir.path().to_path_buf(),
        DaemonConfig {
            daemon_path: PathBuf::from(env!("CARGO_BIN_EXE_fake-setu-daemon")),
            relay: "127.0.0.1:7000".into(),
            label: None,
            adb_path: None,
            relay_pin: None,
            relay_ca: None,
            proxy: None,
            corporate: None,
            audit: false,
        },
        SupervisorOptions::default(),
    );
    let mut states = supervisor.subscribe();
    timeout(
        Duration::from_secs(10),
        states.wait_for(|state| matches!(state, DaemonState::Ready { .. })),
    )
    .await
    .expect("Ready in time")
    .expect("watch alive");
    let daemon = take_report(&report);
    supervisor.stop().await;
    assert_eq!(daemon, "none");
}
