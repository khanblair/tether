//! Validates direct HTTPS ZIP links used by skill installation.

use std::net::IpAddr;

use reqwest::Url;

use super::github_url::parse_github_url;
use crate::skills::SkillsRuntimeError;

const MAX_URL_LENGTH: usize = 2048;

/// The validated source form for one skill installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkillInstallUrl {
    /// A GitHub repository or skill folder.
    Github {
        /// The optional folder selected by a `/tree/<ref>/...` URL.
        folder: Option<String>,
    },
    /// A direct HTTPS ZIP link.
    Direct {
        /// The host and path shown to the person in the preview.
        label: String,
    },
}

impl SkillInstallUrl {
    /// Returns the optional GitHub folder selected by the URL.
    pub(crate) fn folder(&self) -> Option<&str> {
        match self {
            Self::Github { folder } => folder.as_deref(),
            Self::Direct { .. } => None,
        }
    }

    /// Returns the source label shown in the install preview.
    pub(crate) fn source_label(&self, original: &str) -> String {
        match self {
            Self::Github { .. } => original.to_owned(),
            Self::Direct { label } => label.clone(),
        }
    }
}

/// Validates either supported remote install URL form.
pub(crate) fn parse_skill_install_url(url: &str) -> Result<SkillInstallUrl, SkillsRuntimeError> {
    if let Ok((_, _, _, folder)) = parse_github_url(url) {
        return Ok(SkillInstallUrl::Github { folder });
    }
    let parsed = parse_direct_zip_url(url)?;
    Ok(SkillInstallUrl::Direct {
        label: source_label(&parsed),
    })
}

/// Validates a direct HTTPS link whose path ends in `.zip`.
pub(crate) fn parse_direct_zip_url(url: &str) -> Result<Url, SkillsRuntimeError> {
    if url.len() > MAX_URL_LENGTH {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    let parsed = Url::parse(url).map_err(|_| SkillsRuntimeError::InvalidUrl)?;
    if !valid_https_target(&parsed) || !parsed.path().to_ascii_lowercase().ends_with(".zip") {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    Ok(parsed)
}

/// Returns whether an HTTPS redirect target has an allowed public DNS host.
pub(crate) fn valid_https_target(url: &Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port().is_some_and(|port| port != 443)
    {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host_without_brackets = host.trim_matches(['[', ']']);
    if host_without_brackets.parse::<IpAddr>().is_ok() {
        return false;
    }
    let host = host_without_brackets
        .trim_end_matches('.')
        .to_ascii_lowercase();
    !host.is_empty()
        && host != "localhost"
        && ![".localhost", ".local", ".internal", ".lan", ".home.arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}

fn source_label(url: &Url) -> String {
    format!("{}{}", url.host_str().unwrap_or_default(), url.path())
}

#[cfg(test)]
mod tests {
    use super::parse_direct_zip_url;

    #[test]
    fn direct_zip_url_validation_table() {
        let accepted = [
            "https://example.com/a/skill.zip",
            "https://cdn.example.com/x.ZIP?token=abc",
        ];
        for url in accepted {
            assert!(parse_direct_zip_url(url).is_ok(), "{url} was rejected");
        }

        let long_url = format!("https://example.com/{}.zip", "a".repeat(3000));
        let rejected = [
            "http://example.com/a.zip",
            "https://127.0.0.1/s.zip",
            "https://[::1]/s.zip",
            "https://localhost/s.zip",
            "https://192.168.1.5/s.zip",
            "https://user:pw@example.com/s.zip",
            "https://example.com:8443/s.zip",
            "https://example.com/s.txt",
            "https://printer.local/s.zip",
            "https://example.com/s.zip#fragment",
        ];
        for url in rejected {
            assert!(parse_direct_zip_url(url).is_err(), "{url} was accepted");
        }
        assert!(parse_direct_zip_url(&long_url).is_err());
    }
}
