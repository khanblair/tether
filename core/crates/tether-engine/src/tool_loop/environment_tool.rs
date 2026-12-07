//! The live environment report tool.

use std::sync::Arc;

use serde_json::Value;
use tether_providers::{BoxFuture, ToolSpec};

use crate::environment::EnvironmentSource;
use crate::permissions::Effect;
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};

const ENVIRONMENT_DESCRIPTION: &str = "Show what you can do right now: executors, network, git, GitHub, skills, memory, the vault, and the permission mode, and what is missing and how the person can fix it. Call it when a command fails with no executor or when you are unsure what is available.";

/// Reads the current environment available to the session.
pub struct EnvironmentTool {
    source: Arc<dyn EnvironmentSource>,
}

impl EnvironmentTool {
    /// Creates an environment tool backed by a live report source.
    #[must_use]
    pub fn new(source: Arc<dyn EnvironmentSource>) -> Self {
        Self { source }
    }
}

impl ToolHandler for EnvironmentTool {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: "environment".to_owned(),
            description: ENVIRONMENT_DESCRIPTION.to_owned(),
            input_schema_json: r#"{"type":"object","properties":{},"additionalProperties":false}"#
                .to_owned(),
        }]
    }

    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        _context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        if name != "environment" {
            return Err("unknown tool".to_owned());
        }
        let value: Value = serde_json::from_str(args_json)
            .map_err(|_| "environment arguments must be a JSON object".to_owned())?;
        let object = value
            .as_object()
            .ok_or("environment arguments must be a JSON object")?;
        if !object.is_empty() {
            return Err("environment takes no arguments".to_owned());
        }
        Ok(PreparedCall {
            tool: name.to_owned(),
            effect: Effect::Read,
            target: "environment".to_owned(),
            executor: None,
            payload: Value::Null,
        })
    }

    fn execute<'a>(
        &'a self,
        _call: PreparedCall,
        _context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move {
            let report = self.source.report();
            let mut text = report.render_block();
            append_missing(&mut text, &report.issues());
            Ok(ToolOutput { text })
        })
    }
}

fn append_missing(text: &mut String, issues: &[crate::environment::EnvironmentIssue]) {
    if issues.is_empty() {
        return;
    }
    text.push_str("\n\nMissing:");
    for issue in issues {
        text.push_str("\n- ");
        text.push_str(&issue.text);
        text.push_str(" Fix: ");
        text.push_str(&issue.fix);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::environment::{CiState, EnvironmentReport, GitState, LinuxState};
    use tether_types::PermissionMode;
    use tether_workspace::PathGuard;

    struct Source(Mutex<EnvironmentReport>);

    impl EnvironmentSource for Source {
        fn report(&self) -> EnvironmentReport {
            self.0.lock().expect("source lock").clone()
        }
    }

    fn report() -> EnvironmentReport {
        EnvironmentReport {
            project_name: "Demo".into(),
            workspace_open: true,
            sandbox_programs: vec!["node".into()],
            linux: LinuxState::Ready,
            ci: CiState::NotConfigured,
            linux_network: Some(true),
            git: GitState {
                repository: true,
                branch: Some("main".into()),
                remote: Some("owner/project".into()),
                github_user: Some("owner".into()),
                identity_set: true,
            },
            mode: PermissionMode::Ask,
            skills: 2,
            profile: None,
            chat: false,
            moved_chat_folder: None,
        }
    }

    fn context(guard: &PathGuard) -> PrepareContext<'_> {
        PrepareContext { guard }
    }

    #[test]
    fn tool_is_read_only_and_has_no_arguments() {
        let source = Arc::new(Source(Mutex::new(report())));
        let tool = EnvironmentTool::new(source);
        let specs = tool.specs();
        assert_eq!(specs.len(), 1);
        assert!(specs[0].description.len() < 600);
        let root = tempfile::tempdir().expect("temporary directory");
        let guard = PathGuard::new(root.path()).expect("guard");
        let call = tool
            .prepare("environment", "{}", &context(&guard))
            .expect("call");
        assert_eq!(call.effect, Effect::Read);
        assert!(
            tool.prepare("environment", r#"{"extra":true}"#, &context(&guard))
                .is_err()
        );
    }

    #[tokio::test]
    async fn output_has_no_missing_section_when_report_is_ready() {
        let tool = EnvironmentTool::new(Arc::new(Source(Mutex::new(report()))));
        let root = tempfile::tempdir().expect("temporary directory");
        let guard = PathGuard::new(root.path()).expect("guard");
        let call = tool
            .prepare("environment", "{}", &context(&guard))
            .expect("call");
        let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
        let session = tether_types::SessionId::new("session");
        let call_id = tether_types::ToolCallId::new("call");
        let output = tool
            .execute(
                call,
                ExecuteContext {
                    session_id: &session,
                    tool_call_id: &call_id,
                    cancel: tokio_util::sync::CancellationToken::new(),
                    sink: None,
                    guard: &guard,
                    before_edit: &mut before_edit,
                },
            )
            .await
            .expect("output");
        assert!(output.text.contains("Project: \"Demo\""));
        assert!(!output.text.contains("Missing:"));
    }

    #[tokio::test]
    async fn output_lists_each_missing_issue_with_its_fix() {
        let mut value = report();
        value.linux = LinuxState::NotSetUp;
        value.linux_network = None;
        value.git.github_user = None;
        value.git.identity_set = false;
        value.git.repository = false;
        value.workspace_open = false;
        let tool = EnvironmentTool::new(Arc::new(Source(Mutex::new(value))));
        let root = tempfile::tempdir().expect("temporary directory");
        let guard = PathGuard::new(root.path()).expect("guard");
        let call = tool
            .prepare("environment", "{}", &context(&guard))
            .expect("call");
        let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
        let session = tether_types::SessionId::new("session");
        let call_id = tether_types::ToolCallId::new("call");
        let output = tool
            .execute(
                call,
                ExecuteContext {
                    session_id: &session,
                    tool_call_id: &call_id,
                    cancel: tokio_util::sync::CancellationToken::new(),
                    sink: None,
                    guard: &guard,
                    before_edit: &mut before_edit,
                },
            )
            .await
            .expect("output");
        assert!(output.text.contains("Missing:"));
        assert!(output.text.contains(
            "- Linux mode is not set up. Fix: Settings, Executors, Linux mode, Install."
        ));
        assert!(
            output
                .text
                .contains("- Not signed in to GitHub. Fix: Settings, GitHub, Sign in.")
        );
        assert!(output
            .text
            .contains("- The project folder could not be opened, so the agent has no tools. Fix: Check the project folder in Projects."));
    }
}
