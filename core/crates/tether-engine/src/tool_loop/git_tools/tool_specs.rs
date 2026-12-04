//! Tool specifications for the Git and GitHub actions.

use serde_json::{Value, json};
use tether_providers::ToolSpec;

use super::github_api;
use super::{MAX_PATH, MAX_TEXT};

/// Returns the model-facing specifications for every Git and GitHub tool.
pub(super) fn specs() -> Vec<ToolSpec> {
    local_specs()
        .into_iter()
        .chain(remote_specs())
        .chain(std::iter::once(github_api::spec()))
        .map(|(name, description, schema)| ToolSpec {
            name: name.to_owned(),
            description: description.to_owned(),
            input_schema_json: schema.to_string(),
        })
        .collect()
}

fn local_specs() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        (
            "git_status",
            "Read the current Git status. Use it before deciding what to change.",
            json!({"type":"object","properties":{},"additionalProperties":false}),
        ),
        (
            "git_init",
            "Initialize a Git repository in this project.",
            json!({"type":"object","properties":{"default_branch":{"type":"string","maxLength":100}},"additionalProperties":false}),
        ),
        (
            "git_diff",
            "Read a compact Git diff. Use staged=true for the proposed commit.",
            json!({"type":"object","properties":{"staged":{"type":"boolean"},"path":{"type":"string","maxLength":MAX_PATH},"from":{"type":"string","maxLength":200},"to":{"type":"string","maxLength":200}},"additionalProperties":false}),
        ),
        (
            "git_log",
            "Read recent Git commits, optionally limited to one path.",
            json!({"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":50},"path":{"type":"string","maxLength":MAX_PATH}},"additionalProperties":false}),
        ),
        (
            "git_branch",
            "Create and optionally switch to a local branch for the task.",
            json!({"type":"object","properties":{"name":{"type":"string","maxLength":100},"from":{"type":"string","maxLength":200},"switch":{"type":"boolean"}},"additionalProperties":false}),
        ),
        (
            "git_commit",
            "Stage selected changes and create a commit with the saved identity.",
            json!({"type":"object","properties":{"message":{"type":"string","minLength":1,"maxLength":MAX_TEXT},"paths":{"type":"array","maxItems":100,"items":{"type":"string","maxLength":MAX_PATH}}},"required":["message"],"additionalProperties":false}),
        ),
    ]
}

fn remote_specs() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        (
            "git_push",
            "Push the current branch to origin after the normal remote-action guard. It needs no Linux mode and uses the person's GitHub login.",
            json!({"type":"object","properties":{"branch":{"type":"string","maxLength":100},"force":{"type":"boolean"},"delete":{"type":"boolean"}},"additionalProperties":false}),
        ),
        (
            "pr_create",
            "Open a pull request from the pushed current branch.",
            json!({"type":"object","properties":{"title":{"type":"string","minLength":1,"maxLength":200},"body":{"type":"string","maxLength":20000},"base":{"type":"string","maxLength":100},"draft":{"type":"boolean"}},"required":["title"],"additionalProperties":false}),
        ),
        (
            "pr_status",
            "Read pull request checks and review comments for the current branch.",
            json!({"type":"object","properties":{"number":{"type":"integer","minimum":1}},"additionalProperties":false}),
        ),
        (
            "github_repo_create",
            "Create a GitHub repository and connect it to this project.",
            json!({"type":"object","properties":{"name":{"type":"string","minLength":1,"maxLength":100},"private":{"type":"boolean"},"description":{"type":"string","maxLength":20000}},"required":["name"],"additionalProperties":false}),
        ),
    ]
}
