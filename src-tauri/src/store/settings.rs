//! DT-12: daemon start settings in an atomic desktop-only JSON file.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::commands::settings::{validate, SettingsInput};

/// The four daemon start values. No `Debug`: a proxy URL must never be
/// printed (AD-5), even though credentials are rejected before saving.
#[derive(Clone, PartialEq, Default)]
pub struct ConnectionSettings {
    pub label: Option<String>,
    pub relay: Option<String>,
    pub relay_pin: Option<String>,
    pub proxy: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    label: Option<String>,
    relay: Option<String>,
    relay_pin: Option<String>,
    proxy: Option<String>,
}

pub struct SettingsStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SettingsStore {
    pub fn new(state_dir: &Path) -> Self {
        Self {
            path: state_dir.join("desktop-settings.json"),
            lock: Mutex::new(()),
        }
    }

    /// Missing, malformed, wrong version, or any value the validator rejects
    /// loads as the default settings. `fallback_relay` is the same built-in
    /// relay `validate` saw at Apply time, so a pin saved with an empty relay
    /// field (pinning the built-in `wss://` relay) survives a restart.
    pub fn load(&self, fallback_relay: Option<&str>) -> ConnectionSettings {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return ConnectionSettings::default();
        };
        let Ok(file) = serde_json::from_str::<File>(&text) else {
            return ConnectionSettings::default();
        };
        if file.version != 1 {
            return ConnectionSettings::default();
        }
        let input = SettingsInput {
            label: file.label.unwrap_or_default(),
            relay: file.relay.unwrap_or_default(),
            relay_pin: file.relay_pin.unwrap_or_default(),
            proxy: file.proxy.unwrap_or_default(),
        };
        validate(&input, fallback_relay).unwrap_or_default()
    }

    pub fn save(&self, settings: &ConnectionSettings) -> io::Result<()> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let file = File {
            version: 1,
            label: settings.label.clone(),
            relay: settings.relay.clone(),
            relay_pin: settings.relay_pin.clone(),
            proxy: settings.proxy.clone(),
        };
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = self.path.with_file_name("desktop-settings.json.tmp");
        let mut out = std::fs::File::create(&temp)?;
        serde_json::to_writer_pretty(&mut out, &file).map_err(io::Error::other)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }
}
