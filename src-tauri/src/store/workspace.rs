//! The persisted Solo|Corporate choice (`<app-data>/setu/desktop-workspace.json`).

// Implementation follows the failing tests below.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_corrupt_file_reads_as_solo() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = WorkspaceStore::new(dir.path());
        assert_eq!(store.load(), WorkspaceMode::Solo);

        std::fs::write(
            dir.path().join("setu").join("desktop-workspace.json"),
            "not json",
        )
        .expect("corrupt file");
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
