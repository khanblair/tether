//! Ten editable local scheduled-task starters.

use crate::ScheduleTemplate;

/// The exact starter catalog. Copying one creates a disabled draft.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "all ten catalog definitions remain explicit and auditable"
)]
pub fn templates() -> Vec<ScheduleTemplate> {
    vec![
        ScheduleTemplate {
            id: "daily-project-briefing",
            version: 1,
            title: "Daily project briefing",
            description: "Summarize changes and the next useful action in a selected project.",
            required_capability: "project files",
            prompt: "Read this project's recent work and give me a short briefing with open risks and next actions.",
        },
        ScheduleTemplate {
            id: "github-issue-triage",
            version: 1,
            title: "GitHub issue triage",
            description: "Review new and changed issues for the selected repository.",
            required_capability: "GitHub connection",
            prompt: "Review the repository's new and changed GitHub issues. Group duplicates, identify blockers, and propose priorities without changing issues.",
        },
        ScheduleTemplate {
            id: "pr-review-digest",
            version: 1,
            title: "PR review digest",
            description: "Summarize pull requests that need attention.",
            required_capability: "GitHub connection",
            prompt: "Summarize open pull requests, review requests, and unresolved feedback for this project. Link each source.",
        },
        ScheduleTemplate {
            id: "ci-failure-digest",
            version: 1,
            title: "CI failure digest",
            description: "Report recent failing checks and likely causes.",
            required_capability: "CI and GitHub connection",
            prompt: "Inspect recent CI failures for this project and summarize failing checks, likely causes, and the smallest next action.",
        },
        ScheduleTemplate {
            id: "dependency-update-check",
            version: 1,
            title: "Dependency update check",
            description: "Review relevant dependency updates without applying them.",
            required_capability: "project files and network",
            prompt: "Inspect dependency manifests and current update information. Report compatible updates, security relevance, and risks without editing files.",
        },
        ScheduleTemplate {
            id: "repository-health-check",
            version: 1,
            title: "Repository health check",
            description: "Check repository status and maintenance signals.",
            required_capability: "project files and Git",
            prompt: "Review repository health: uncommitted changes, stale branches, failing checks, and maintenance risks. Report only.",
        },
        ScheduleTemplate {
            id: "weekly-release-readiness",
            version: 1,
            title: "Weekly release readiness",
            description: "Prepare a release readiness report.",
            required_capability: "project files, GitHub, and CI",
            prompt: "Review release readiness for this project: tests, CI, open blockers, versioning, and documentation. Give a concise checklist with sources.",
        },
        ScheduleTemplate {
            id: "weekly-cost-and-usage",
            version: 1,
            title: "Weekly cost and usage",
            description: "Summarize local model usage and spend.",
            required_capability: "local usage history",
            prompt: "Summarize the past week's model usage and cost for this project, including notable changes and budget risks.",
        },
        ScheduleTemplate {
            id: "open-todo-roundup",
            version: 1,
            title: "Open TODO roundup",
            description: "Collect open TODOs from the project and recent sessions.",
            required_capability: "project files and session history",
            prompt: "Find open TODOs in this project and recent sessions. Group them by area and suggest a priority order with source links.",
        },
        ScheduleTemplate {
            id: "workspace-change-summary",
            version: 1,
            title: "Workspace change summary",
            description: "Summarize changes to the selected workspace.",
            required_capability: "project files and Git",
            prompt: "Summarize recent workspace changes, changed files, and possible follow-up checks for this project. Do not edit files.",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_ten_distinct_complete_entries() {
        let catalog = templates();
        assert_eq!(catalog.len(), 10);
        assert_eq!(
            catalog
                .iter()
                .map(|template| template.id)
                .collect::<HashSet<_>>()
                .len(),
            10
        );
        assert!(catalog.iter().all(|template| template.version == 1
            && !template.prompt.is_empty()
            && !template.required_capability.is_empty()));
    }
}
