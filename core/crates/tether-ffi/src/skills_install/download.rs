//! Downloads GitHub and direct HTTPS skill ZIPs with bounded public DNS.

use std::error::Error;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use tokio::runtime::Runtime;

use super::BODY_CAP;
use super::github_url::github_zip_url;
use super::zip_url::{parse_skill_install_url, valid_https_target};
use crate::skills::SkillsRuntimeError;

/// A seam for fake ZIP downloads in tests.
pub(crate) trait SkillDownloader: Send + Sync {
    /// Downloads a ZIP body for a validated URL.
    fn download(&self, url: &str) -> Result<Vec<u8>, SkillsRuntimeError>;
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RemoteDownloader;

impl SkillDownloader for RemoteDownloader {
    fn download(&self, url: &str) -> Result<Vec<u8>, SkillsRuntimeError> {
        let source = parse_skill_install_url(url)?;
        let runtime = Runtime::new().map_err(|_| SkillsRuntimeError::Unavailable)?;
        match source {
            super::zip_url::SkillInstallUrl::Github { .. } => {
                let download_url = github_zip_url(url)?;
                let client = github_client()?;
                runtime.block_on(fetch_body(client, download_url))
            }
            super::zip_url::SkillInstallUrl::Direct { .. } => {
                let client = direct_client()?;
                runtime.block_on(fetch_body(client, url.to_owned()))
            }
        }
    }
}

/// Builds the HTTP client used by GitHub downloads.
fn github_client() -> Result<Client, SkillsRuntimeError> {
    remote_client(reqwest::redirect::Policy::custom(|attempt| {
        let target = attempt.url();
        let github_host = target
            .host_str()
            .is_some_and(|host| host == "github.com" || host == "codeload.github.com");
        if github_host && target.scheme() == "https" {
            attempt.follow()
        } else {
            attempt.stop()
        }
    }))
}

/// Builds the HTTP client used by direct ZIP links.
fn direct_client() -> Result<Client, SkillsRuntimeError> {
    remote_client(reqwest::redirect::Policy::custom(|attempt| {
        if direct_redirect_allowed(attempt.url(), attempt.previous().len()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    }))
}

fn remote_client(policy: reqwest::redirect::Policy) -> Result<Client, SkillsRuntimeError> {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .no_proxy()
        .dns_resolver(Arc::new(PublicDnsResolver))
        .redirect(policy)
        .build()
        .map_err(|_| SkillsRuntimeError::Unavailable)
}

/// Returns whether a direct-link redirect is safe to follow.
pub(crate) fn direct_redirect_allowed(url: &reqwest::Url, previous_count: usize) -> bool {
    previous_count < 5 && valid_https_target(url)
}

/// Resolves DNS names and returns only publicly routable addresses.
#[derive(Debug, Default)]
struct PublicDnsResolver;

impl Resolve for PublicDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addresses = tokio::task::spawn_blocking(move || resolve_public_addresses(&host))
                .await
                .map_err(boxed_error)??;
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

fn resolve_public_addresses(host: &str) -> Result<Vec<SocketAddr>, Box<dyn Error + Send + Sync>> {
    let addresses = (host, 0)
        .to_socket_addrs()
        .map_err(boxed_error)?
        .filter(|address| is_public_ip(address.ip()))
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        return Err(boxed_error(std::io::Error::new(
            std::io::ErrorKind::AddrNotAvailable,
            "the skill host has no public address",
        )));
    }
    Ok(addresses)
}

/// Classifies an address as public enough for a remote skill download.
pub(crate) fn is_public_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            let [first, second, _, _] = address.octets();
            first != 0
                && first != 10
                && first != 127
                && !(first == 169 && second == 254)
                && !(first == 172 && (16..=31).contains(&second))
                && !(first == 192 && second == 168)
                && !(first == 100 && (64..=127).contains(&second))
                && first < 224
        }
        IpAddr::V6(address) => {
            if let Some(mapped) = address.to_ipv4() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            let first = address.segments()[0];
            !address.is_loopback()
                && !address.is_unspecified()
                && !address.is_multicast()
                && (first & 0xfe00) != 0xfc00
                && (first & 0xffc0) != 0xfe80
        }
    }
}

fn boxed_error<E>(error: E) -> Box<dyn Error + Send + Sync>
where
    E: Error + Send + Sync + 'static,
{
    Box::new(error)
}

/// Streams the response body and rejects anything over the size cap.
async fn fetch_body(client: Client, download_url: String) -> Result<Vec<u8>, SkillsRuntimeError> {
    let mut response = client
        .get(download_url)
        .send()
        .await
        .map_err(|error| map_request_error(&error))?
        .error_for_status()
        .map_err(|error| map_request_error(&error))?;
    if response
        .content_length()
        .is_some_and(|size| size > BODY_CAP as u64)
    {
        return Err(SkillsRuntimeError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| map_request_error(&error))?
    {
        append_capped(&mut bytes, &chunk)?;
    }
    Ok(bytes)
}

fn map_request_error(error: &reqwest::Error) -> SkillsRuntimeError {
    if error.is_connect() || error.is_timeout() {
        SkillsRuntimeError::Offline
    } else {
        SkillsRuntimeError::Download
    }
}

fn append_capped(bytes: &mut Vec<u8>, chunk: &[u8]) -> Result<(), SkillsRuntimeError> {
    if bytes.len().saturating_add(chunk.len()) > BODY_CAP {
        return Err(SkillsRuntimeError::TooLarge);
    }
    bytes.extend_from_slice(chunk);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::{direct_redirect_allowed, is_public_ip};

    #[test]
    fn address_filter_rejects_private_and_accepts_public_addresses() {
        let rejected = [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ];
        for address in rejected {
            assert!(
                !is_public_ip(address.parse::<IpAddr>().unwrap()),
                "{address}"
            );
        }
        for address in ["8.8.8.8", "2606:4700:4700::1111"] {
            assert!(
                is_public_ip(address.parse::<IpAddr>().unwrap()),
                "{address}"
            );
        }
    }

    #[test]
    fn direct_redirect_policy_requires_https_public_hosts_and_five_or_fewer_hops() {
        let public = reqwest::Url::parse("https://cdn.example.com/next").unwrap();
        let http = reqwest::Url::parse("http://cdn.example.com/next").unwrap();
        let private = reqwest::Url::parse("https://printer.local/next").unwrap();
        assert!(direct_redirect_allowed(&public, 0));
        assert!(direct_redirect_allowed(&public, 4));
        assert!(!direct_redirect_allowed(&public, 5));
        assert!(!direct_redirect_allowed(&http, 0));
        assert!(!direct_redirect_allowed(&private, 0));
    }
}
