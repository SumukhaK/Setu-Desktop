//! Atomic 0600 writes of the daemon's identity file.

// Implementation follows the failing tests below.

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
