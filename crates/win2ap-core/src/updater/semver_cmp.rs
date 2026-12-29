use semver::Version;

pub fn running_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0))
}

pub fn parse_version(text: &str) -> Option<Version> {
    Version::parse(text.trim()).ok()
}

/// True when `latest` is strictly newer than the running build.
pub fn is_newer_version(latest: &str, current: &Version) -> bool {
    match parse_version(latest) {
        Some(v) => v > *current,
        None => false,
    }
}

pub fn tag_to_version(tag: &str) -> Option<Version> {
    let t = tag.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    parse_version(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_when_patch_bumps() {
        let current = Version::new(0, 2, 0);
        assert!(is_newer_version("0.2.1", &current));
        assert!(!is_newer_version("0.2.0", &current));
        assert!(!is_newer_version("0.1.9", &current));
    }

    #[test]
    fn tag_strips_v_prefix() {
        assert_eq!(
            tag_to_version("v1.0.0"),
            Some(Version::new(1, 0, 0))
        );
    }
}