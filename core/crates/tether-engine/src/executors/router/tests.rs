use std::collections::BTreeSet;

use tether_types::Executor;

use super::*;

#[test]
fn network_classifier_covers_package_fetches_and_git_but_not_ls() {
    assert!(command_needs_network("apk add ripgrep"));
    assert!(command_needs_network("npm install"));
    assert!(command_needs_network("cargo fetch"));
    assert!(command_needs_network("git pull"));
    assert!(command_needs_network("curl https://example.test"));
    assert!(command_needs_network("wget https://example.test/file"));
    assert!(!command_needs_network("ls -la"));
}

fn availability(programs: &[&str], linux_ready: bool, ci_ready: bool) -> Availability {
    Availability {
        sandbox_programs: programs.iter().map(|program| (*program).into()).collect(),
        linux_ready,
        ci_ready,
    }
}

fn input(command: &str, availability: Availability) -> RouteInput {
    RouteInput {
        command: command.into(),
        requested: None,
        project_default: None,
        availability,
    }
}

#[test]
fn tokenizer_supports_quotes_and_escapes() {
    assert_eq!(
        tokenize(r#"python -c "print(1)""#),
        Ok(vec!["python", "-c", "print(1)"]
            .into_iter()
            .map(String::from)
            .collect())
    );
    assert_eq!(tokenize("echo a | wc"), Err(ShellFeature::Pipe));
    assert_eq!(
        tokenize("echo 'a | b'"),
        Ok(vec!["echo".into(), "a | b".into()])
    );
    assert_eq!(tokenize("echo a && echo b"), Err(ShellFeature::And));
    assert_eq!(tokenize("echo a || echo b"), Err(ShellFeature::Or));
    assert_eq!(tokenize("echo a; echo b"), Err(ShellFeature::Semicolon));
    assert_eq!(tokenize("echo a &"), Err(ShellFeature::Background));
    assert_eq!(tokenize("(echo a)"), Err(ShellFeature::Subshell));
    assert_eq!(tokenize("echo *.rs"), Err(ShellFeature::Glob));
    assert_eq!(tokenize("echo $HOME"), Err(ShellFeature::Variable));
    assert_eq!(
        tokenize("FOO=bar echo"),
        Err(ShellFeature::EnvironmentAssignment)
    );
    assert_eq!(tokenize("cat <<EOF"), Err(ShellFeature::HereDoc));
}

#[test]
fn router_prefers_sandbox_and_maps_pytest() {
    let route = Router::route(&input(
        "pytest -q",
        availability(&["python", "pytest"], false, true),
    ))
    .unwrap();
    assert_eq!(route.executor, Executor::Sandbox);
    assert_eq!(
        route.argv,
        Some(
            vec!["python", "-m", "pytest", "-q"]
                .into_iter()
                .map(String::from)
                .collect()
        )
    );
    assert_eq!(
        route.reason,
        "pytest is provided by the installed runtime pack"
    );
}

#[test]
fn router_uses_linux_then_ci_for_shell_features() {
    let route = Router::route(&input("echo a | wc", availability(&[], true, true))).unwrap();
    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(
        route.reason,
        "uses a pipe, which the sandbox cannot run, so Linux mode is used"
    );

    let route = Router::route(&input("echo a | wc", availability(&[], false, true))).unwrap();
    assert_eq!(route.executor, Executor::Ci);
    assert_eq!(
        route.reason,
        "uses a pipe, Linux mode is not set up, so CI is used"
    );
}

#[test]
fn router_keeps_toolchains_in_linux_mode_even_when_named_by_a_pack() {
    let route = Router::route(&input("npm test", availability(&["npm"], true, true))).unwrap();
    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(
        route.reason,
        "npm requires Linux mode, so Linux mode is used"
    );
}

#[test]
fn package_managers_use_linux_when_ready() {
    for program in ["apk", "pip", "pip3", "apt", "npm"] {
        let route = Router::route(&input(
            &format!("{program} install package"),
            availability(&[program], true, true),
        ))
        .unwrap();
        assert_eq!(route.executor, Executor::Linux, "{program}");
        assert!(route.reason.contains("Linux mode"), "{program}");
    }
}

#[test]
fn package_managers_explain_ci_fallback_or_refusal_without_linux() {
    for program in ["apk", "pip", "pip3", "apt", "npm"] {
        let command = format!("{program} install package");
        let route = Router::route(&input(&command, availability(&[program], false, true))).unwrap();
        assert_eq!(route.executor, Executor::Ci, "{program}");
        assert!(
            route.reason.contains("Linux mode is not set up"),
            "{program}"
        );

        let error =
            Router::route(&input(&command, availability(&[program], false, false))).unwrap_err();
        assert!(error.to_string().contains(&command), "{program}");
    }
}

#[test]
fn router_reports_missing_executor_and_explicit_unavailability() {
    let error = Router::route(&input("npm test", availability(&[], false, false))).unwrap_err();
    assert_eq!(error.to_string(), "no executor is available for npm test");

    let mut request = input("python", availability(&["python"], false, false));
    request.requested = Some(Executor::Linux);
    let error = Router::route(&request).unwrap_err();
    assert_eq!(
        error.to_string(),
        "requested Linux executor is unavailable: Linux mode is not set up"
    );
}

#[test]
fn router_runs_simple_git_in_linux_mode() {
    let route = Router::route(&input("git status", availability(&[], true, true))).unwrap();
    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(route.reason, "git on the command line runs in Linux mode");
}

#[test]
fn router_runs_shell_git_in_linux_mode() {
    let route = Router::route(&input(
        "git add -A && git commit -m change",
        availability(&[], true, true),
    ))
    .unwrap();
    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(route.reason, "git on the command line runs in Linux mode");
}

#[test]
fn router_points_git_to_tools_when_linux_is_missing() {
    let error = Router::route(&input("git status", availability(&[], false, true))).unwrap_err();
    assert_eq!(
        error.to_string(),
        "git on the command line needs Linux mode, which is not set up. Use the git tools instead: git_status, git_diff, git_log, git_branch, git_commit, git_push, git_init, and github_repo_create."
    );
}

#[test]
fn explicit_sandbox_git_still_points_to_tools() {
    let mut request = input("git status", availability(&["git"], true, true));
    request.requested = Some(Executor::Sandbox);
    assert_eq!(
        Router::route(&request).unwrap_err().to_string(),
        "git on the command line needs Linux mode, which is not set up. Use the git tools instead: git_status, git_diff, git_log, git_branch, git_commit, git_push, git_init, and github_repo_create."
    );
}

#[test]
fn router_accepts_project_default_when_available() {
    let mut request = input("python -c print", availability(&["python"], true, true));
    request.project_default = Some(Executor::Linux);
    let route = Router::route(&request).unwrap();
    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(route.reason, "uses the project default executor");
}

#[test]
fn sandbox_project_default_falls_back_when_the_pack_cannot_run_the_command() {
    let mut request = input("npm test", availability(&["python"], true, true));
    request.project_default = Some(Executor::Sandbox);

    let route = Router::route(&request).unwrap();

    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(
        route.reason,
        "npm requires Linux mode, so Linux mode is used"
    );
}

#[test]
fn sandbox_project_default_reports_the_existing_no_executor_error() {
    let mut request = input("npm test", availability(&["python"], false, false));
    request.project_default = Some(Executor::Sandbox);

    assert_eq!(
        Router::route(&request),
        Err(RouteError::NoExecutor {
            command: "npm test".into()
        })
    );
}

#[test]
fn sandbox_project_default_falls_back_for_shell_features() {
    let mut request = input("ls | wc -l", availability(&["ls", "wc"], true, true));
    request.project_default = Some(Executor::Sandbox);

    let route = Router::route(&request).unwrap();

    assert_eq!(route.executor, Executor::Linux);
    assert_eq!(
        route.reason,
        "uses a pipe, which the sandbox cannot run, so Linux mode is used"
    );
}

#[test]
fn sandbox_project_default_uses_a_pack_for_a_runnable_command() {
    let mut request = input("node --version", availability(&["node"], true, true));
    request.project_default = Some(Executor::Sandbox);

    let route = Router::route(&request).unwrap();

    assert_eq!(route.executor, Executor::Sandbox);
    assert_eq!(route.argv, Some(vec!["node".into(), "--version".into()]));
}

#[test]
fn sandbox_project_default_keeps_git_on_the_git_tools_route() {
    let mut request = input("git status", availability(&["git"], true, true));
    request.project_default = Some(Executor::Sandbox);

    assert_eq!(Router::route(&request).unwrap_err(), RouteError::GitTools);
}

#[test]
fn tokenizer_rejects_newline_and_unterminated_quote() {
    assert_eq!(tokenize("echo\nnext"), Err(ShellFeature::InvalidSyntax));
    assert_eq!(
        tokenize("echo 'unfinished"),
        Err(ShellFeature::InvalidSyntax)
    );
}

#[test]
fn router_rejects_invalid_shell_syntax_for_explicit_linux() {
    let mut request = input("echo\nnext", availability(&[], true, false));
    request.requested = Some(Executor::Linux);
    assert_eq!(Router::route(&request), Err(RouteError::InvalidCommand));
}

#[test]
fn tokenizer_keeps_empty_quoted_arguments() {
    assert_eq!(
        tokenize("echo \"\""),
        Ok(vec!["echo".into(), String::new()])
    );
}

#[test]
fn explicit_sandbox_requires_the_requested_program() {
    let mut request = input("sqlite3 app.db", availability(&["python"], true, true));
    request.requested = Some(Executor::Sandbox);
    let error = Router::route(&request).unwrap_err();
    assert_eq!(
        error.to_string(),
        "requested Sandbox executor is unavailable: no verified runtime pack provides sqlite3"
    );
}

#[test]
fn availability_keeps_program_names_sorted() {
    let value = availability(&["node", "python"], false, false);
    assert_eq!(
        value.sandbox_programs,
        BTreeSet::from(["node".into(), "python".into()])
    );
}
