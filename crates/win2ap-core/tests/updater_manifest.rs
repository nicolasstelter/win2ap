use win2ap_core::updater::{is_newer_version, running_version, UpdateManifest};

#[test]
fn parse_fixture_manifest() {
    let text = include_str!("fixtures/update-manifest.json");
    let m: UpdateManifest = serde_json::from_str(text).expect("manifest JSON");
    assert_eq!(m.version, "9.9.9");
    assert_eq!(m.setup_file_name, "win2ap-9.9.9-x64-setup.exe");
    assert!(is_newer_version(&m.version, &running_version()));
}
