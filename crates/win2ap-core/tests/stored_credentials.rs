//! Table-driven integration coverage for pairing credential parsing.

#[path = "fixtures/credentials.rs"]
mod credential_fixtures;
#[path = "fixtures/io.rs"]
mod io_fixtures;

use credential_fixtures::{run_credential_parse_table, CredentialParseCase};
use io_fixtures::{isolated_temp_dir, write_temp_file};

#[test]
fn parse_stored_credentials_table() {
    let hex64 = "ab".repeat(32);
    let legacy_five = format!("node-label:{hex64}:{hex64}:{hex64}:{hex64}");

    run_credential_parse_table(&[
        CredentialParseCase {
            label: "legacy_five_part_with_label",
            raw: legacy_five,
            should_parse: true,
        },
        CredentialParseCase {
            label: "whitespace_trimmed_garbage",
            raw: "  not-valid  ".into(),
            should_parse: false,
        },
        CredentialParseCase {
            label: "empty",
            raw: String::new(),
            should_parse: false,
        },
        CredentialParseCase {
            label: "random_colons",
            raw: "a:b:c".into(),
            should_parse: false,
        },
    ]);
}

#[test]
fn tempfile_fixture_roundtrip_smoke() {
    let dir = isolated_temp_dir();
    let path = write_temp_file(&dir, "pairing.json", r#"{"credentials":"x"}"#);
    let text = std::fs::read_to_string(path).expect("read temp pairing file");
    assert!(text.contains("credentials"));
}
