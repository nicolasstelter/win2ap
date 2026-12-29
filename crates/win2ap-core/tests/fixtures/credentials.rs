#[derive(Debug, Clone)]
pub struct CredentialParseCase {
    pub label: &'static str,
    pub raw: String,
    pub should_parse: bool,
}

pub fn run_credential_parse_table(cases: &[CredentialParseCase]) {
    use win2ap_core::parse_stored_credentials;

    for case in cases {
        let result = parse_stored_credentials(&case.raw);
        assert_eq!(
            result.is_ok(),
            case.should_parse,
            "{}: expected parse ok={}",
            case.label,
            case.should_parse
        );
    }
}
