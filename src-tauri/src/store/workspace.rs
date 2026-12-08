//! The persisted Solo|Corporate choice (`<app-data>/setu/desktop-workspace.json`).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// The workspace the user selected at the last start.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceMode {
    #[default]
    Solo,
    Corporate,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    mode: WorkspaceMode,
}

pub struct WorkspaceStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl WorkspaceStore {
    pub fn new(app_data: &Path) -> Self {
        Self {
            path: app_data.join("setu").join("desktop-workspace.json"),
            lock: Mutex::new(()),
        }
    }

    /// Missing, malformed or an unknown mode reads as Solo.
    pub fn load(&self) -> WorkspaceMode {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return WorkspaceMode::Solo;
        };
        let Ok(file) = serde_json::from_str::<File>(&text) else {
            return WorkspaceMode::Solo;
        };
        if file.version != 1 {
            return WorkspaceMode::Solo;
        }
        file.mode
    }

    /// Atomic, like the settings store.
    pub fn save(&self, mode: WorkspaceMode) -> io::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = self.path.with_extension("json.tmp");
        let mut out = std::fs::File::create(&temp)?;
        serde_json::to_writer_pretty(&mut out, &File { version: 1, mode })
            .map_err(io::Error::other)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&temp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_corrupt_file_reads_as_solo() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = WorkspaceStore::new(dir.path());
        assert_eq!(store.load(), WorkspaceMode::Solo);

        let path = dir.path().join("setu").join("desktop-workspace.json");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(&path, "not json").expect("corrupt file");
        assert_eq!(store.load(), WorkspaceMode::Solo);
    }

    #[test]
    fn the_choice_round_trips_atomically() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = WorkspaceStore::new(dir.path());
        store.save(WorkspaceMode::Corporate).expect("save");
        assert_eq!(store.load(), WorkspaceMode::Corporate);

        let path = dir.path().join("setu").join("desktop-workspace.json");
        let text = std::fs::read_to_string(&path).expect("file");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(value["version"], 1);
        assert_eq!(value["mode"], "corporate");
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn an_unknown_mode_reads_as_solo() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("setu").join("desktop-workspace.json");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(&path, r#"{"version":1,"mode":"hybrid"}"#).expect("file");
        assert_eq!(WorkspaceStore::new(dir.path()).load(), WorkspaceMode::Solo);
    }
}
