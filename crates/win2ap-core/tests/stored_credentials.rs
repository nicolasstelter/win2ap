//! Table-driven integration coverage for pairing credential parsing.

mod fixtures;

use fixtures::{isolated_temp_dir, run_credential_parse_table, write_temp_file, CredentialParseCase};

#[test]
fn parse_stored_credentials_table() {
    let hex64 = "ab".repeat(32);
    let legacy_five = format!("node-label:{hex64}:{hex64}:{hex64}:{hex64}");
    assert!(win2ap_core::parse_stored_credentials(&legacy_five).is_ok());

    run_credential_parse_table(&[
        CredentialParseCase {
            label: "whitespace_trimmed_garbage",
            raw: "  not-valid  ",
            should_parse: false,
        },
        CredentialParseCase {
            label: "empty",
            raw: "",
            should_parse: false,
        },
        CredentialParseCase {
            label: "random_colons",
            raw: "a:b:c",
            should_parse: false,
        },
    ]);
}

#[test]
fn tempfile_fixture_roundtrip_smoke() {
    let dir = isolated_temp_dir();
    let path = write_temp_file(dir.path(), "pairing.json", r#"{"credentials":"x"}"#);
    let text = std::fs::read_to_string(path).expect("read temp pairing file");
    assert!(text.contains("credentials"));
}