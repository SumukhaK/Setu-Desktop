//! Desktop-local state that never reaches the daemon or the phone.

pub mod nicknames;
pub mod settings;
pub mod workspace;

use std::io;
use std::path::Path;

use serde::Serialize;

/// Write `value` as pretty JSON atomically: `<path>.tmp` in the same
/// directory, `sync_all`, then rename over `path` (`MoveFileEx` with
/// `MOVEFILE_REPLACE_EXISTING` on Windows). Creates the parent directory.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut temp_name = path.file_name().unwrap_or_default().to_owned();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    let mut out = std::fs::File::create(&temp)?;
    serde_json::to_writer_pretty(&mut out, value).map_err(io::Error::other)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&temp, path)
}
