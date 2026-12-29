use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use std::env;

pub const DEFAULT_GITHUB_OWNER: &str = "nicolasstelter";
pub const DEFAULT_GITHUB_REPO: &str = "win2ap";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateManifest {
    pub version: String,
    pub tag: String,
    #[serde(rename = "setupFileName")]
    pub setup_file_name: String,
    pub setup_download_url: String,
    pub sha256_sums_url: String,
    pub release_notes_url: String,
    pub published_at: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    published_at: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub(crate) fn http_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent("win2ap-updater")
        .build()
        .context("HTTP client")
}

pub fn fetch_manifest() -> Result<UpdateManifest> {
    if let Ok(url) = env::var("WIN2AP_UPDATE_MANIFEST_URL") {
        if !url.is_empty() {
            return fetch_static_manifest(&url);
        }
    }
    fetch_github_latest()
}

fn fetch_static_manifest(url: &str) -> Result<UpdateManifest> {
    let client = http_client()?;
    let text = client
        .get(url)
        .send()
        .context("fetch update manifest")?
        .error_for_status()
        .context("update manifest HTTP status")?
        .text()
        .context("read update manifest")?;
    serde_json::from_str(&text).context("parse update manifest JSON")
}

fn fetch_github_latest() -> Result<UpdateManifest> {
    let owner = env::var("WIN2AP_GITHUB_OWNER").unwrap_or_else(|_| DEFAULT_GITHUB_OWNER.into());
    let repo = env::var("WIN2AP_GITHUB_REPO").unwrap_or_else(|_| DEFAULT_GITHUB_REPO.into());
    let allow_prerelease = env::var("WIN2AP_ALLOW_PRERELEASE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let client = http_client()?;
    let release: GhRelease = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .context("GitHub releases API")?
        .error_for_status()
        .context("GitHub releases HTTP status")?
        .json()
        .context("parse GitHub release JSON")?;

    if release.draft {
        anyhow::bail!("latest release is a draft");
    }
    if release.prerelease && !allow_prerelease {
        anyhow::bail!("latest release is prerelease");
    }

    let version = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name)
        .to_string();
    let setup_file_name = format!("win2ap-{version}-x64-setup.exe");
    let setup_download_url = release
        .assets
        .iter()
        .find(|a| a.name == setup_file_name)
        .map(|a| a.browser_download_url.clone())
        .ok_or_else(|| anyhow!("release missing asset {setup_file_name}"))?;
    let sha256_sums_url = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt")
        .map(|a| a.browser_download_url.clone())
        .ok_or_else(|| anyhow!("release missing SHA256SUMS.txt"))?;

    Ok(UpdateManifest {
        version,
        tag: release.tag_name,
        setup_file_name,
        setup_download_url,
        sha256_sums_url,
        release_notes_url: release.html_url,
        published_at: release.published_at,
    })
}

pub fn fetch_text_url(client: &reqwest::blocking::Client, url: &str) -> Result<String> {
    if !url.starts_with("https://") {
        anyhow::bail!("refusing non-HTTPS URL");
    }
    client
        .get(url)
        .send()
        .with_context(|| format!("GET {url}"))?
        .error_for_status()
        .with_context(|| format!("HTTP status for {url}"))?
        .text()
        .with_context(|| format!("read body from {url}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_text_url_rejects_non_https() {
        let client = http_client().unwrap();
        let err = fetch_text_url(&client, "http://example.com/x").unwrap_err();
        assert!(err.to_string().contains("HTTPS"));
    }
}

pub fn download_to_path(
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &std::path::Path,
) -> Result<()> {
    if !url.starts_with("https://") {
        anyhow::bail!("refusing non-HTTPS URL");
    }
    let mut resp = client
        .get(url)
        .send()
        .with_context(|| format!("GET {url}"))?
        .error_for_status()
        .with_context(|| format!("HTTP status for {url}"))?;
    let mut file =
        std::fs::File::create(dest).with_context(|| format!("create {}", dest.display()))?;
    std::io::copy(&mut resp, &mut file).with_context(|| format!("write {}", dest.display()))?;
    Ok(())
}
