use tether_quality::{ProseKind, check_prose};
use tether_vcs::{CheckRun, GithubError, PullRequestComment, PullRequestInfo};

pub(super) async fn pr_card(
    client: &tether_vcs::GithubClient,
    owner: &str,
    repo_name: &str,
    pr: &PullRequestInfo,
) -> Result<String, String> {
    let checks = client
        .pull_request_checks(owner, repo_name, &pr.head_sha)
        .await
        .map_err(|error| error.to_string())?;
    let comments = client
        .pull_request_comments(owner, repo_name, pr.number)
        .await
        .map_err(|error| error.to_string())?;
    Ok(pr_card_text(pr, checks, &comments))
}

pub(super) fn pr_card_text(
    pr: &PullRequestInfo,
    checks: Vec<CheckRun>,
    comments: &[PullRequestComment],
) -> String {
    let checks = checks
        .into_iter()
        .map(|check| {
            serde_json::json!({
                "name": check.name,
                "status": check.status,
                "conclusion": check.conclusion,
                "url": check.details_url,
            })
        })
        .collect::<Vec<_>>();
    let latest = comments
        .iter()
        .rev()
        .take(3)
        .map(|comment| {
            serde_json::json!({
                "author": comment.author,
                "body": comment.body.chars().take(500).collect::<String>(),
            })
        })
        .collect::<Vec<_>>();
    serde_json::json!({
        "number": pr.number,
        "url": pr.url,
        "title": pr.title,
        "state": pr.state,
        "head": pr.head_ref,
        "base": pr.base,
        "checks": checks,
        "comments": {"count": comments.len(), "latest": latest},
    })
    .to_string()
}

pub(super) fn reject_pr_prose(title: &str, body: &str) -> Result<(), String> {
    let mut findings = check_prose(title, ProseKind::Plain);
    findings.extend(check_prose(body, ProseKind::Markdown));
    if findings.is_empty() {
        return Ok(());
    }
    let lines = findings
        .into_iter()
        .map(|finding| {
            format!(
                "warn {} at line {}: {}",
                finding.rule_id, finding.line, finding.message
            )
        })
        .collect::<Vec<_>>();
    Err(format!(
        "PR description has quality findings:\n{}",
        lines.join("\n")
    ))
}

pub(super) fn create_error(error: GithubError) -> String {
    match error {
        GithubError::Validation { messages }
            if messages
                .iter()
                .any(|message| message.contains("head") && message.contains("does not exist")) =>
        {
            "Push the branch first".into()
        }
        other => other.to_string(),
    }
}

pub(super) fn github_client_error(error: &str) -> String {
    if error.contains("not signed in") {
        "Sign in to GitHub in Settings first".to_owned()
    } else {
        error.to_owned()
    }
}

pub(super) fn create_repository_error(error: GithubError) -> String {
    match error {
        GithubError::Validation { messages }
            if messages
                .iter()
                .any(|message| message.to_ascii_lowercase().contains("name already exists")) =>
        {
            "GitHub repository name already exists".into()
        }
        other => other.to_string(),
    }
}
