//! Resolve the local `adb`, run `adb connect` for loopback addresses only, and
//! map its output to a typed outcome.

use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::process::Command;

use crate::process::hide_console;

const DEFAULT_PORT: u16 = 5037;
const DETAIL_LIMIT: usize = 200;
const ADB_ON_PATH: &str = "adb";

/// Where Android Studio puts the SDK: a base directory variable and the path
/// below it.
#[cfg(windows)]
const DEFAULT_SDK: (&str, &str) = ("LOCALAPPDATA", "Android/Sdk");
#[cfg(target_os = "macos")]
const DEFAULT_SDK: (&str, &str) = ("HOME", "Library/Android/sdk");
#[cfg(not(any(windows, target_os = "macos")))]
const DEFAULT_SDK: (&str, &str) = ("HOME", "Android/Sdk");

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AdbConnectOutcome {
    Connected,
    NotLoopback,
    Missing,
    TimedOut,
    Failed { detail: String },
}

/// Find `adb`: `SETU_ADB_PATH`, then `PATH`, then `platform-tools` in the
/// Android SDK. Android Studio installs the SDK without touching `PATH`, so the
/// default SDK folder of this OS is the last place to look (BF-04).
///
/// Returns the bare name `adb` when it is on `PATH` or nowhere at all.
pub fn resolve_adb_path(
    env: impl Fn(&str) -> Option<OsString>,
    is_file: impl Fn(&Path) -> bool,
) -> PathBuf {
    let var = |name: &str| env(name).filter(|value| !value.is_empty());
    if let Some(path) = var("SETU_ADB_PATH") {
        return PathBuf::from(path);
    }

    let executable = format!("adb{}", std::env::consts::EXE_SUFFIX);
    let on_path = var("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| is_file(&dir.join(&executable)))
    });
    if on_path {
        return PathBuf::from(ADB_ON_PATH);
    }

    let (base, default_sdk) = DEFAULT_SDK;
    [
        var("ANDROID_HOME").map(PathBuf::from),
        var("ANDROID_SDK_ROOT").map(PathBuf::from),
        var(base).map(|dir| PathBuf::from(dir).join(default_sdk)),
    ]
    .into_iter()
    .flatten()
    .map(|sdk| sdk.join("platform-tools").join(&executable))
    .find(|candidate| is_file(candidate))
    .unwrap_or_else(|| PathBuf::from(ADB_ON_PATH))
}

/// `resolve_adb_path` against this process's environment and disk.
pub fn installed_adb() -> PathBuf {
    resolve_adb_path(|name| std::env::var_os(name), Path::is_file)
}

/// The daemon's `--adb` value. `None` leaves its own default, `adb` on `PATH`.
pub fn daemon_adb_path(adb: PathBuf) -> Option<PathBuf> {
    (adb != Path::new(ADB_ON_PATH)).then_some(adb)
}

pub fn resolve_adb_server(env_port: Option<String>) -> SocketAddr {
    let port = env_port
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    SocketAddr::from(([127, 0, 0, 1], port))
}

pub fn parse_connect_output(stdout: &str, stderr: &str) -> Result<(), String> {
    let connected = stdout.lines().any(|line| {
        let line = line.trim();
        line.starts_with("connected to ") || line.starts_with("already connected to ")
    });
    if connected {
        return Ok(());
    }

    let detail = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("adb connect failed");
    Err(detail.chars().take(DETAIL_LIMIT).collect())
}

pub async fn adb_connect(adb: &Path, addr: &str, timeout: Duration) -> AdbConnectOutcome {
    let parsed: SocketAddr = match addr.parse() {
        Ok(parsed) => parsed,
        Err(_) => return AdbConnectOutcome::NotLoopback,
    };
    if !parsed.ip().is_loopback() {
        return AdbConnectOutcome::NotLoopback;
    }

    let mut command = Command::new(adb);
    command
        .arg("connect")
        .arg(addr)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    hide_console(command.as_std_mut());
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return AdbConnectOutcome::Missing;
        }
        Err(error) => {
            return AdbConnectOutcome::Failed {
                detail: error.to_string(),
            };
        }
    };

    let output = match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(error)) => {
            return AdbConnectOutcome::Failed {
                detail: error.to_string(),
            };
        }
        Err(_) => return AdbConnectOutcome::TimedOut,
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    match parse_connect_output(&stdout, &stderr) {
        Ok(()) => AdbConnectOutcome::Connected,
        Err(detail) => AdbConnectOutcome::Failed { detail },
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::path::{Path, PathBuf};

    use super::{
        daemon_adb_path, parse_connect_output, resolve_adb_path, resolve_adb_server, DEFAULT_SDK,
    };

    /// Resolve with only these variables set and only these files present.
    fn resolve(vars: &[(&str, &Path)], files: &[PathBuf]) -> PathBuf {
        resolve_adb_path(
            |name| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.as_os_str().to_owned())
            },
            |path| files.iter().any(|file| file == path),
        )
    }

    fn adb_in(dir: &Path) -> PathBuf {
        dir.join(format!("adb{}", std::env::consts::EXE_SUFFIX))
    }

    fn sdk_adb(sdk: &Path) -> PathBuf {
        adb_in(&sdk.join("platform-tools"))
    }

    #[test]
    fn the_override_wins_and_an_empty_one_is_ignored() {
        let (over, tools) = (Path::new("custom/adb"), Path::new("tools"));
        let files = [adb_in(tools)];
        assert_eq!(
            resolve(&[("SETU_ADB_PATH", over), ("PATH", tools)], &files),
            over
        );
        assert_eq!(
            resolve(&[("SETU_ADB_PATH", Path::new("")), ("PATH", tools)], &files),
            Path::new("adb")
        );
    }

    #[test]
    fn adb_on_path_wins_over_the_sdk() {
        let (tools, home) = (Path::new("tools"), Path::new("sdk"));
        assert_eq!(
            resolve(
                &[("PATH", tools), ("ANDROID_HOME", home)],
                &[adb_in(tools), sdk_adb(home)]
            ),
            Path::new("adb")
        );
    }

    #[test]
    fn falls_back_through_the_sdk_folders_in_order() {
        let (home, root, base) = (Path::new("home"), Path::new("root"), Path::new("base"));
        let vars = [
            ("PATH", Path::new("empty")),
            ("ANDROID_HOME", home),
            ("ANDROID_SDK_ROOT", root),
            (DEFAULT_SDK.0, base),
        ];
        let default_adb = sdk_adb(&base.join(DEFAULT_SDK.1));
        let all = [sdk_adb(home), sdk_adb(root), default_adb.clone()];
        assert_eq!(resolve(&vars, &all), sdk_adb(home));
        assert_eq!(resolve(&vars, &all[1..]), sdk_adb(root));
        assert_eq!(resolve(&vars, &all[2..]), default_adb);
    }

    #[test]
    fn adb_found_nowhere_stays_the_bare_name() {
        assert_eq!(resolve(&[], &[]), Path::new("adb"));
    }

    #[test]
    fn the_daemon_gets_only_a_path_it_would_not_find_itself() {
        assert_eq!(daemon_adb_path(PathBuf::from("adb")), None);
        let sdk = sdk_adb(Path::new("sdk"));
        assert_eq!(daemon_adb_path(sdk.clone()), Some(sdk));
    }

    #[test]
    fn resolves_the_adb_server_port() {
        assert_eq!(
            resolve_adb_server(None),
            SocketAddr::from(([127, 0, 0, 1], 5037))
        );
        assert_eq!(
            resolve_adb_server(Some("5038".to_owned())),
            SocketAddr::from(([127, 0, 0, 1], 5038))
        );
        assert_eq!(
            resolve_adb_server(Some("nope".to_owned())),
            SocketAddr::from(([127, 0, 0, 1], 5037))
        );
        assert_eq!(
            resolve_adb_server(Some("70000".to_owned())),
            SocketAddr::from(([127, 0, 0, 1], 5037))
        );
    }

    #[test]
    fn accepts_connected_and_already_connected_lines() {
        assert_eq!(
            parse_connect_output("connected to 127.0.0.1:41377\n", ""),
            Ok(())
        );
        assert_eq!(
            parse_connect_output("  already connected to 127.0.0.1:41377  \n", ""),
            Ok(())
        );
    }

    #[test]
    fn returns_the_first_stdout_line_as_the_detail() {
        assert_eq!(
            parse_connect_output(
                "failed to connect to 127.0.0.1:41377\nsecond line\n",
                "stderr detail"
            ),
            Err("failed to connect to 127.0.0.1:41377".to_owned())
        );
    }

    #[test]
    fn falls_back_to_stderr_then_a_default() {
        assert_eq!(
            parse_connect_output("\n  \n", "\nerror line\n"),
            Err("error line".to_owned())
        );
        assert_eq!(
            parse_connect_output("", ""),
            Err("adb connect failed".to_owned())
        );
    }

    #[test]
    fn cuts_the_detail_to_two_hundred_characters() {
        let long = "x".repeat(300);
        let detail = parse_connect_output(&long, "").expect_err("not a connected line");
        assert_eq!(detail.chars().count(), 200);
    }
}
