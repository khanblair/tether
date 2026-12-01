//! GitHub release metadata fetching and validation.

use reqwest::header::{ACCEPT, HeaderMap, HeaderValue, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::Deserialize;

use super::version::{self, Version};
use super::{Asset, Release, UpdateCheck, UpdateConfig, UpdateError, valid_asset_url};

const MAX_RELEASE_BODY_BYTES: usize = 1024 * 1024;
const MAX_NOTES_CHARS: usize = 8000;

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    published_at: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

pub(crate) async fn check(
    config: &UpdateConfig,
    current: Version,
    client: &Client,
) -> Result<UpdateCheck, UpdateError> {
    let response = send_request(config, client).await?;
    let release = read_release(response).await?;
    if release.draft || release.prerelease {
        return Err(UpdateError::Unavailable);
    }
    let latest = version::parse_tag(&release.tag_name)?;
    if latest <= current {
        return Ok(UpdateCheck::UpToDate {
            current: current.as_bare(),
            latest: latest.as_bare(),
        });
    }
    newer_release(config, release, latest)
}

async fn send_request(
    config: &UpdateConfig,
    client: &Client,
) -> Result<reqwest::Response, UpdateError> {
    let url = format!(
        "{}/repos/{}/releases/latest",
        config.api_base.trim_end_matches('/'),
        config.repo
    );
    let response = client
        .get(url)
        .headers(request_headers())
        .send()
        .await
        .map_err(|_| UpdateError::Network)?;
    match response.status() {
        StatusCode::NOT_FOUND => Err(UpdateError::Unavailable),
        status if !status.is_success() => Err(UpdateError::Network),
        _ => Ok(response),
    }
}

fn request_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    headers.insert(
        "X-GitHub-Api-Version",
        HeaderValue::from_static("2022-11-28"),
    );
    headers.insert(USER_AGENT, HeaderValue::from_static("tether-updater"));
    headers
}

async fn read_release(mut response: reqwest::Response) -> Result<GitHubRelease, UpdateError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| UpdateError::Network)? {
        if body.len().saturating_add(chunk.len()) > MAX_RELEASE_BODY_BYTES {
            return Err(UpdateError::Invalid);
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| UpdateError::Invalid)
}

fn newer_release(
    config: &UpdateConfig,
    source: GitHubRelease,
    version: Version,
) -> Result<UpdateCheck, UpdateError> {
    let apk_name = asset_name(config, &version.as_bare());
    let apk = source
        .assets
        .iter()
        .find(|asset| asset.name == apk_name)
        .ok_or(UpdateError::Unavailable)?;
    let sums = source
        .assets
        .iter()
        .find(|asset| asset.name == "SHA256SUMS")
        .ok_or(UpdateError::Unavailable)?;
    if !valid_asset_url(config, &apk.browser_download_url)
        || !valid_asset_url(config, &sums.browser_download_url)
    {
        return Err(UpdateError::Invalid);
    }
    Ok(UpdateCheck::Available(Release {
        version: version.as_bare(),
        tag: source.tag_name,
        notes: trim_notes(source.body.as_deref().unwrap_or_default()),
        published_at: source.published_at,
        apk: Asset {
            name: apk.name.clone(),
            url: apk.browser_download_url.clone(),
            size: apk.size,
        },
        sums: Asset {
            name: sums.name.clone(),
            url: sums.browser_download_url.clone(),
            size: sums.size,
        },
    }))
}

/// Selects the release APK name for the configured device ABIs and version.
pub(crate) fn asset_name(config: &UpdateConfig, version: &str) -> String {
    let has_arm64 = config.device_abis.iter().any(|abi| abi == "arm64-v8a");
    if config.device_abis.is_empty() || has_arm64 {
        format!("{}v{version}.apk", config.asset_prefix)
    } else {
        format!("{}universal-v{version}.apk", config.asset_prefix)
    }
}

fn trim_notes(value: &str) -> String {
    value.chars().take(MAX_NOTES_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(abis: &[&str]) -> UpdateConfig {
        UpdateConfig::github().with_device_abis(abis.iter().map(|abi| (*abi).to_owned()).collect())
    }

    #[test]
    fn asset_name_uses_arm64_name_for_empty_abis() {
        assert_eq!(asset_name(&config(&[]), "1.2.3"), "tether-full-v1.2.3.apk");
    }

    #[test]
    fn asset_name_uses_arm64_name_when_arm64_is_supported() {
        assert_eq!(
            asset_name(&config(&["arm64-v8a"]), "1.2.3"),
            "tether-full-v1.2.3.apk"
        );
    }

    #[test]
    fn asset_name_uses_arm64_name_when_arm64_is_first() {
        assert_eq!(
            asset_name(&config(&["arm64-v8a", "armeabi-v7a"]), "1.2.3"),
            "tether-full-v1.2.3.apk"
        );
    }

    #[test]
    fn asset_name_uses_universal_name_for_x86_64() {
        assert_eq!(
            asset_name(&config(&["x86_64"]), "1.2.3"),
            "tether-full-universal-v1.2.3.apk"
        );
    }

    #[test]
    fn asset_name_uses_universal_name_without_arm64() {
        assert_eq!(
            asset_name(&config(&["armeabi-v7a"]), "1.2.3"),
            "tether-full-universal-v1.2.3.apk"
        );
    }
}
