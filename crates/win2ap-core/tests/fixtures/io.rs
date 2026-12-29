use tempfile::TempDir;

pub fn isolated_temp_dir() -> TempDir {
    tempfile::tempdir().expect("create tempdir")
}

pub fn write_temp_file(dir: &TempDir, name: &str, contents: &str) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, contents).expect("write temp file");
    path
}
