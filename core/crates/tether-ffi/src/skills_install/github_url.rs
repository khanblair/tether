//! Parses GitHub skill URLs into the owner, repo, ref, and folder parts.

use reqwest::Url;

use crate::skills::SkillsRuntimeError;

/// Builds the codeload ZIP URL for a validated GitHub skill URL.
pub(super) fn github_zip_url(url: &str) -> Result<String, SkillsRuntimeError> {
    let (owner, repo, reference, _) = parse_github_url(url)?;
    Ok(format!(
        "https://codeload.github.com/{}/{}/zip/{}",
        owner,
        repo,
        reference.as_deref().unwrap_or("HEAD")
    ))
}

fn url_segments(url: &str) -> Result<Vec<String>, SkillsRuntimeError> {
    let parsed = Url::parse(url).map_err(|_| SkillsRuntimeError::InvalidUrl)?;
    if parsed.scheme() != "https"
        || parsed.host_str() != Some("github.com")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    let mut segments = parsed
        .path_segments()
        .ok_or(SkillsRuntimeError::InvalidUrl)?
        .map(str::to_owned)
        .collect::<Vec<_>>();
    while segments.last().is_some_and(String::is_empty) {
        segments.pop();
    }
    Ok(segments)
}

fn repo_name(segments: &[String]) -> Result<String, SkillsRuntimeError> {
    if segments.len() < 2
        || segments[0].is_empty()
        || segments[1].is_empty()
        || segments[0] == "."
        || segments[0] == ".."
        || segments[1] == "."
        || segments[1] == ".."
    {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    Ok(segments[1]
        .strip_suffix(".git")
        .filter(|repo| !repo.is_empty())
        .unwrap_or(&segments[1])
        .to_owned())
}

fn tree_parts(segments: &[String]) -> Result<(String, String), SkillsRuntimeError> {
    if segments.len() < 5 || segments[2] != "tree" {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    if segments[3].is_empty()
        || segments[3] == "."
        || segments[3] == ".."
        || segments[4..]
            .iter()
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(SkillsRuntimeError::InvalidUrl);
    }
    Ok((segments[3].clone(), segments[4..].join("/")))
}

/// Returns owner, repo, optional ref, and optional folder path.
pub(super) fn parse_github_url(
    url: &str,
) -> Result<(String, String, Option<String>, Option<String>), SkillsRuntimeError> {
    let segments = url_segments(url)?;
    let repo = repo_name(&segments)?;
    if segments.len() == 2 {
        return Ok((segments[0].clone(), repo, None, None));
    }
    let (reference, folder) = tree_parts(&segments)?;
    Ok((segments[0].clone(), repo, Some(reference), Some(folder)))
}
