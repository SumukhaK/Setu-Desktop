//! Atomic 0600 writes of the daemon's identity file.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Create an empty identity file when missing. Never truncates an existing
/// file; the daemon exits if `--identity-file` does not exist.
pub fn ensure(path: &Path) -> io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    create_parent(path)?;
    create_new_private(path)?;
    Ok(())
}

/// Replace the token atomically: temp file in the same directory, then
/// rename. 0600 on Unix; on Windows the file lives under the user's app data
/// directory and the ACL is inherited (no `chmod` equivalent).
pub fn write(path: &Path, token: &str) -> io::Result<()> {
    create_parent(path)?;
    let temp = temp_path(path);
    let result = write_temp(&temp, token).and_then(|()| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// The token, trimmed; an empty or missing file reads as `None`.
pub fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty())
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(".tmp");
    PathBuf::from(name)
}

fn create_parent(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_new_private(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map(drop)
}

#[cfg(not(unix))]
fn create_new_private(path: &Path) -> io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map(drop)
}

#[cfg(unix)]
fn write_temp(path: &Path, token: &str) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(token.as_bytes())?;
    file.sync_all()
}

#[cfg(not(unix))]
fn write_temp(path: &Path, token: &str) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(token.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_replaces_the_token_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("identity.jwt");
        std::fs::write(&path, "OLD").expect("old token");
        write(&path, "NEW-TOKEN").expect("write");
        assert_eq!(read(&path).as_deref(), Some("NEW-TOKEN"));
        assert_eq!(
            std::fs::read_dir(dir.path()).expect("dir").count(),
            1,
            "only the identity file remains"
        );
    }

    #[test]
    fn ensure_creates_an_empty_file_and_never_truncates() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("identity.jwt");
        ensure(&path).expect("create");
        assert_eq!(read(&path), None);
        std::fs::write(&path, "TOKEN").expect("token");
        ensure(&path).expect("keep");
        assert_eq!(read(&path).as_deref(), Some("TOKEN"));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_0600_on_unix() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("identity.jwt");
        ensure(&path).expect("create");
        assert_eq!(
            std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        write(&path, "TOKEN").expect("write");
        assert_eq!(
            std::fs::metadata(&path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}
