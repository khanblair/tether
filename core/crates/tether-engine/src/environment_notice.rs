//! Short, safe notices for changes between live environment reports.

use tether_types::PermissionMode;

use crate::environment::{EnvironmentReport, LinuxState, mode_allowance, mode_label};

const MAX_NAMES: usize = 8;
const MAX_NAME_CHARS: usize = 64;

/// The environment fields that may be mentioned after a turn changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentSnapshot {
    /// Linux mode readiness.
    pub linux: LinuxState,
    /// Project network access for Linux mode.
    pub linux_network: Option<bool>,
    /// The saved GitHub login, if any.
    pub github_user: Option<String>,
    /// Whether a Git commit identity is saved.
    pub identity_set: bool,
    /// Sanitized, sorted runtime pack names.
    pub sandbox_packs: Vec<String>,
    /// The permission mode.
    pub mode: PermissionMode,
    /// Sanitized, sorted tool names.
    pub tools: Vec<String>,
}

impl EnvironmentSnapshot {
    /// Builds the notice snapshot from one report and this turn's tools.
    #[must_use]
    pub fn from_report(report: &EnvironmentReport, tool_names: &[String]) -> Self {
        Self {
            linux: report.linux,
            linux_network: report.linux_network,
            github_user: report.git.github_user.clone(),
            identity_set: report.git.identity_set,
            sandbox_packs: clean_names(&report.sandbox_programs),
            mode: report.mode,
            tools: clean_names(tool_names),
        }
    }
}

/// Describes safe, user-relevant changes between two turns.
#[must_use]
pub fn notice(previous: &EnvironmentSnapshot, current: &EnvironmentSnapshot) -> Option<String> {
    let mut lines = Vec::new();
    add_linux_change(&mut lines, previous.linux, current.linux);
    add_network_change(&mut lines, previous.linux_network, current.linux_network);
    add_github_change(
        &mut lines,
        previous.github_user.as_deref(),
        current.github_user.as_deref(),
    );
    add_identity_change(&mut lines, previous.identity_set, current.identity_set);
    let previous_packs = clean_names(&previous.sandbox_packs);
    let current_packs = clean_names(&current.sandbox_packs);
    add_packs_change(&mut lines, &previous_packs, &current_packs);
    add_mode_change(&mut lines, previous.mode, current.mode);
    let previous_tools = clean_names(&previous.tools);
    let current_tools = clean_names(&current.tools);
    add_tool_changes(&mut lines, &previous_tools, &current_tools);
    lines.truncate(6);
    (!lines.is_empty()).then(|| {
        format!(
            "Environment changed since your last turn:\n- {}",
            lines.join("\n- ")
        )
    })
}

fn add_linux_change(lines: &mut Vec<String>, previous: LinuxState, current: LinuxState) {
    if previous == current {
        return;
    }
    let text = match current {
        LinuxState::Ready => "Linux mode is now ready.",
        LinuxState::NotSetUp => "Linux mode is no longer ready (not set up).",
        LinuxState::NeedsRepair => "Linux mode needs repair.",
    };
    lines.push(text.to_owned());
}

fn add_network_change(lines: &mut Vec<String>, previous: Option<bool>, current: Option<bool>) {
    if previous == current {
        return;
    }
    let Some(current) = current else {
        return;
    };
    let text = if current {
        "The project network is now on."
    } else {
        "The project network is now off."
    };
    lines.push(text.to_owned());
}

fn add_github_change(lines: &mut Vec<String>, previous: Option<&str>, current: Option<&str>) {
    if previous == current {
        return;
    }
    let Some(current) = current else {
        lines.push("The person signed out of GitHub.".to_owned());
        return;
    };
    let login = valid_login(current).map_or("a GitHub account", |value| value);
    lines.push(format!("The person signed in to GitHub as {login}."));
}

fn add_identity_change(lines: &mut Vec<String>, previous: bool, current: bool) {
    if previous == current {
        return;
    }
    let text = if current {
        "A git identity is now set."
    } else {
        "The git identity was removed."
    };
    lines.push(text.to_owned());
}

fn add_packs_change(lines: &mut Vec<String>, previous: &[String], current: &[String]) {
    if previous != current {
        lines.push(format!(
            "Runtime packs changed: now {}.",
            format_names(current)
        ));
    }
}

fn add_mode_change(lines: &mut Vec<String>, previous: PermissionMode, current: PermissionMode) {
    if previous != current {
        lines.push(format!(
            "The permission mode is now {} ({}).",
            mode_label(current),
            mode_allowance(current)
        ));
    }
}

fn add_tool_changes(lines: &mut Vec<String>, previous: &[String], current: &[String]) {
    let added = difference(current, previous);
    if !added.is_empty() {
        lines.push(format!("New tools: {}.", format_names(&added)));
    }
    let removed = difference(previous, current);
    if !removed.is_empty() {
        lines.push(format!(
            "Tools no longer available: {}.",
            format_names(&removed)
        ));
    }
}

fn difference(left: &[String], right: &[String]) -> Vec<String> {
    left.iter()
        .filter(|name| !right.contains(name))
        .cloned()
        .collect()
}

fn format_names(names: &[String]) -> String {
    if names.is_empty() {
        return "none".to_owned();
    }
    let shown = names.iter().take(MAX_NAMES).cloned().collect::<Vec<_>>();
    let remaining = names.len().saturating_sub(shown.len());
    let mut text = shown.join(", ");
    if remaining > 0 {
        text.push_str(", and ");
        text.push_str(&remaining.to_string());
        text.push_str(" more");
    }
    text
}

fn clean_names(names: &[String]) -> Vec<String> {
    let mut cleaned = names
        .iter()
        .filter_map(|name| sanitize_name(name))
        .collect::<Vec<_>>();
    cleaned.sort();
    cleaned.dedup();
    cleaned
}

fn sanitize_name(name: &str) -> Option<String> {
    let cleaned = name
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-' | ':')
        })
        .take(MAX_NAME_CHARS)
        .collect::<String>();
    (!cleaned.is_empty()).then_some(cleaned)
}

fn valid_login(login: &str) -> Option<&str> {
    if login.chars().count() <= 39
        && !login.is_empty()
        && login
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        Some(login)
    } else {
        None
    }
}
