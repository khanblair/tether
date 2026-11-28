use std::sync::{Arc, Mutex};

use super::super::{BackgroundProcesses, LinuxRunnerLike};
use super::RunTools;
use super::environment::extra_env;
use super::run_tests::{CaptureEnvironmentRunner, assert_git_environment, run_tools_with_runner};
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};
use tether_types::{SessionId, ToolCallId};
use tether_vcs::Identity;
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

fn env_value<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
    environment
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn git_auth_environment_pins_transport_and_config_sources() {
    let provider: super::environment::GitIdentityProvider = Arc::new(|| None);
    let token = tether_secrets::Secret::from_text("ghp_test_token_value");
    let environment = extra_env(&provider, Some(&token));

    assert_eq!(env_value(&environment, "GIT_ALLOW_PROTOCOL"), Some("https"));
    assert_eq!(env_value(&environment, "GIT_CONFIG_NOSYSTEM"), Some("1"));
    assert_eq!(
        env_value(&environment, "GIT_CONFIG_GLOBAL"),
        Some("/dev/null")
    );
}

async fn execute_call(
    tools: &mut RunTools,
    call: PreparedCall,
    guard: &PathGuard,
    call_id: &str,
) -> ToolOutput {
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    tools
        .execute(
            call,
            ExecuteContext {
                session_id: &SessionId::new("session"),
                tool_call_id: &ToolCallId::new(call_id),
                cancel: CancellationToken::new(),
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn linux_foreground_and_background_read_identity_when_they_start() {
    let root = tempfile::tempdir().unwrap();
    let environments = Arc::new(Mutex::new(Vec::new()));
    let identity = Arc::new(Mutex::new(None::<Identity>));
    let identity_for_provider = Arc::clone(&identity);
    let provider = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::clone(&environments),
        output: Some("Local: http://localhost:5123/\n".into()),
    });
    let runner: Arc<dyn LinuxRunnerLike> = provider;
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    tools = tools.with_git_identity(Arc::new(move || {
        identity_for_provider.lock().unwrap().clone()
    }));

    let foreground = tools
        .prepare(
            "run",
            r#"{"command":"git status","executor":"linux"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    *identity.lock().unwrap() = Some(Identity {
        name: "Blair Khan".into(),
        email: "blair@example.test".into(),
    });
    execute_call(&mut tools, foreground, &guard, "foreground").await;

    let sink: Arc<dyn crate::EventSink> = Arc::new(super::run_tests::TestSink);
    let manager = Arc::new(BackgroundProcesses::new(SessionId::new("session"), sink));
    tools.background = Some(Arc::clone(&manager));
    let background = tools
        .prepare(
            "run",
            r#"{"command":"git fetch","executor":"linux","background":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute_call(&mut tools, background, &guard, "background").await;
    manager.shutdown();

    let captured = environments.lock().unwrap();
    assert_eq!(captured.len(), 2);
    for environment in captured.iter() {
        assert_git_environment(environment, Some(("Blair Khan", "blair@example.test")));
    }
}

#[tokio::test]
async fn linux_run_without_saved_identity_keeps_only_safe_git_values() {
    let root = tempfile::tempdir().unwrap();
    let environments = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::clone(&environments),
        output: None,
    });
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git status","executor":"linux"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute_call(&mut tools, call, &guard, "call").await;

    assert_git_environment(&environments.lock().unwrap()[0], None);
}

#[tokio::test]
async fn git_login_failures_get_the_hint_only_for_git_commands() {
    let advice = "Next: the git command line has no GitHub login. Use git_push for pushing, or the git tools for the rest. If you must use the command line, run the same single git command again with git_auth: true and the person will be asked.";
    for marker in [
        "fatal: could not read Username for 'https://github.com'",
        "fatal: could not read Password for 'https://github.com'",
        "fatal: terminal prompts disabled",
        "fatal: Authentication failed",
        "fatal: Invalid username or password",
        "remote: HTTP Basic: Access denied",
        "The requested URL returned error: 401",
        "The requested URL returned error: 403",
    ] {
        let output = output_for_command(marker, "git push").await;
        assert!(output.contains(advice), "{marker}");
    }

    let output = output_for_command("fatal: terminal prompts disabled", "npm install").await;
    assert!(!output.contains(advice));
}

async fn output_for_command(marker: &str, command: &str) -> String {
    let root = tempfile::tempdir().unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureEnvironmentRunner {
        environments: Arc::new(Mutex::new(Vec::new())),
        output: Some(marker.into()),
    });
    let (mut tools, guard) = run_tools_with_runner(root.path(), runner);
    let arguments = format!(r#"{{"command":"{command}","executor":"linux"}}"#);
    let call = tools
        .prepare("run", &arguments, &PrepareContext { guard: &guard })
        .unwrap();
    execute_call(&mut tools, call, &guard, "call").await.text
}
