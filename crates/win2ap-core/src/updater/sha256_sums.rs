use anyhow::{anyhow, Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub fn parse_sums(text: &str) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (hash, name) = line
            .split_once(char::is_whitespace)
            .ok_or_else(|| anyhow!("invalid SHA256SUMS line: {line}"))?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            anyhow::bail!("invalid SHA-256 hex in line: {line}");
        }
        map.insert(name.trim().to_string(), hash.to_ascii_lowercase());
    }
    Ok(map)
}

pub fn verify_file_sha256(path: &Path, expected: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    let got = format!("{:x}", hasher.finalize());
    let exp = expected.to_ascii_lowercase();
    if got != exp {
        anyhow::bail!(
            "checksum mismatch for {}: expected {exp}, got {got}",
            path.display()
        );
    }
    Ok(())
}

pub fn expected_hash_for<'a>(sums: &'a HashMap<String, String>, filename: &str) -> Result<&'a str> {
    sums.get(filename)
        .map(String::as_str)
        .ok_or_else(|| anyhow!("no checksum entry for {filename}"))
}

#[allow(dead_code)]
pub fn read_sums_file(path: &Path) -> Result<HashMap<String, String>> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let reader = BufReader::new(file);
    let mut text = String::new();
    for line in reader.lines() {
        text.push_str(&line?);
        text.push('\n');
    }
    parse_sums(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_gnu_style_line() {
        let map = parse_sums("abcd0123456789abcdef0123456789abcdef0123456789abcdef0123456789ab  win2ap-0.2.0-x64-setup.exe\n").unwrap();
        assert_eq!(
            map.get("win2ap-0.2.0-x64-setup.exe").map(String::as_str),
            Some("abcd0123456789abcdef0123456789abcdef0123456789abcdef0123456789ab")
        );
    }

    #[test]
    fn verify_file_matches_sums_line() {
        use sha2::{Digest, Sha256};
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("payload.bin");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"win2ap-updater-test").unwrap();
        let hash = format!("{:x}", Sha256::digest(b"win2ap-updater-test"));
        let sums = parse_sums(&format!("{hash}  payload.bin\n")).unwrap();
        let expected = expected_hash_for(&sums, "payload.bin").unwrap();
        verify_file_sha256(&path, expected).unwrap();
    }

    #[test]
    fn verify_rejects_wrong_hash() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("payload.bin");
        std::fs::write(&path, b"x").unwrap();
        let err = verify_file_sha256(&path, &"0".repeat(64)).unwrap_err();
        assert!(err.to_string().contains("checksum mismatch"));
    }
}
