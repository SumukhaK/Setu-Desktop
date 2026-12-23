//! Local ADB adapter: loopback-only device tracking and `adb connect`.

pub mod connect;
pub mod protocol;
pub mod track;

pub use connect::{
    adb_connect, daemon_adb_path, installed_adb, resolve_adb_server, AdbConnectOutcome,
};
pub use track::{start, AdbDevice, AdbSnapshot, AdbWatcher};
