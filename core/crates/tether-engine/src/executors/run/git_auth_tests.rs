use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use super::{GitCredentialProvider, LinuxRunners, RunTools};
use crate::executors::{CiExecutor, CiRunRequest, ExecutorError, LinuxRunnerLike, RunReport};
use crate::tool_loop::{ExecuteContext, PrepareContext, ToolHandler};
use tether_linux::{
    GuestEnvironment, LinuxError, LinuxRunReport, OutputSink, RunCommand, RunRequest,
};
use tether_secrets::Secret;
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

fn write_config(root: &std::path::Path, config: &str) {
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join(".git/config"), config).unwrap();
}

struct TestCi;

impl CiExecutor for TestCi {
    fn run<'a>(
        &'a self,
        _request: CiRunRequest,
        _sink: Option<&'a dyn crate::EventSink>,
    ) -> tether_providers::BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(std::future::ready(Err(ExecutorError::NotConfigured)))
    }
}

struct CountingCredentials {
    reads: Arc<AtomicUsize>,
}

impl GitCredentialProvider for CountingCredentials {
    fn has_token(&self) -> bool {
        true
    }

    fn token(&self) -> Result<Secret, String> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(Secret::from_text("github-token-12345"))
    }
}

struct CaptureRunner {
    requests: Arc<Mutex<Vec<RunRequest>>>,
}

impl LinuxRunnerLike for CaptureRunner {
    fn run(
        &self,
        request: &RunRequest,
        _sink: &mut dyn OutputSink,
        _cancel: &CancellationToken,
    ) -> Result<LinuxRunReport, LinuxError> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(LinuxRunReport {
            outcome: tether_linux::RunOutcome::Exited(0),
            elapsed: std::time::Duration::from_millis(1),
            output_bytes: 0,
            output_truncated: false,
        })
    }
}

fn tools(
    root: &std::path::Path,
    runner: Arc<dyn LinuxRunnerLike>,
    credentials: Arc<dyn GitCredentialProvider>,
    baseline: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
) -> (RunTools, PathGuard) {
    if !root.join(".git").exists() {
        write_config(
            root,
            "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
        );
    }
    wire_tools(root, runner, credentials, baseline)
}

fn wire_tools(
    root: &std::path::Path,
    runner: Arc<dyn LinuxRunnerLike>,
    credentials: Arc<dyn GitCredentialProvider>,
    baseline: Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
) -> (RunTools, PathGuard) {
    let guard = PathGuard::new(root).unwrap();
    let runners = LinuxRunners {
        network_off: Arc::clone(&runner),
        network_on: runner,
    };
    let tools = RunTools::new(root.join("packs"))
        .unwrap()
        .with_linux_provider(
            Arc::new(move || Some(runners.clone())),
            Arc::new(TestCi),
            None,
            Arc::new(|_| true),
        )
        .with_git_credentials(credentials)
        .with_git_baseline(baseline);
    (tools, guard)
}

async fn execute(
    tools: &RunTools,
    call: crate::tool_loop::PreparedCall,
    guard: &PathGuard,
) -> Result<(), String> {
    let mut before_edit = |_paths: &[std::path::PathBuf]| Ok(());
    tools
        .execute(
            call,
            ExecuteContext {
                session_id: &tether_types::SessionId::new("session"),
                tool_call_id: &tether_types::ToolCallId::new("call"),
                cancel: CancellationToken::new(),
                sink: None,
                guard,
                before_edit: &mut before_edit,
            },
        )
        .await
        .map(|_| ())
}

#[tokio::test]
async fn baseline_failure_does_not_read_the_token() {
    let root = tempfile::tempdir().unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::clone(&reads),
        }),
        Arc::new(|| Err("changed".into())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    let error = execute(&tools, call, &guard).await.unwrap_err();
    assert!(error.contains("Linux mode's git or its libraries were changed"));
    assert_eq!(reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn authenticated_runs_use_absolute_git_and_git_auth_environment() {
    let root = tempfile::tempdir().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::clone(&requests),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push --force-with-lease origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, call, &guard).await.unwrap();
    let request = requests.lock().unwrap().pop().unwrap();
    assert_eq!(
        request.command,
        RunCommand::Argv(vec![
            "/usr/bin/git".into(),
            "push".into(),
            "--force-with-lease".into(),
            "origin".into(),
            "main".into(),
        ])
    );
    assert_eq!(request.environment, GuestEnvironment::GitAuth);
}

#[test]
fn git_auth_refuses_repository_config_that_can_change_git_execution() {
    for (key, config) in [
        (
            "core.sshCommand",
            "[core]\n\tsshCommand = /workspace/script\n",
        ),
        (
            "url",
            "[url \"https://github.com/\"]\n\tinsteadOf = https://example.test/\n",
        ),
        (
            "http.https://github.com/.sslVerify",
            "[http \"https://github.com/\"]\n\tsslVerify = false\n",
        ),
        ("http.proxy", "[http]\n\tproxy = http://proxy.test\n"),
        ("credential.helper", "[credential]\n\thelper = store\n"),
        ("core.pager", "[core]\n\tpager = less\n"),
        ("alias.co", "[alias]\n\tco = checkout\n"),
    ] {
        let root = tempfile::tempdir().unwrap();
        write_config(root.path(), config);
        let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
            requests: Arc::new(Mutex::new(Vec::new())),
        });
        let (tools, guard) = tools(
            root.path(),
            runner,
            Arc::new(CountingCredentials {
                reads: Arc::new(AtomicUsize::new(0)),
            }),
            Arc::new(|| Ok(())),
        );
        let error = tools
            .prepare(
                "run",
                r#"{"command":"git push origin main","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .unwrap_err();
        assert!(error.contains(key), "{key}: {error}");
        assert!(error.contains("Remove it from .git/config, or run the command without git_auth."));
    }
}

#[test]
fn git_auth_refuses_invalid_github_remotes_and_unsafe_config() {
    for config in [
        "[include]\n\tpath = /workspace/config\n",
        "[remote \"origin\"]\n\turl = git@github.com:o/r.git\n",
        "[remote \"origin\"]\n\turl = ssh://git@github.com/o/r.git\n",
        "[remote \"origin\"]\n\turl = https://evil.example/o/r\n",
        "[remote \"origin\"]\n\turl = https://github.com@evil.example/o/r\n",
    ] {
        let root = tempfile::tempdir().unwrap();
        write_config(root.path(), config);
        let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
            requests: Arc::new(Mutex::new(Vec::new())),
        });
        let (tools, guard) = tools(
            root.path(),
            runner,
            Arc::new(CountingCredentials {
                reads: Arc::new(AtomicUsize::new(0)),
            }),
            Arc::new(|| Ok(())),
        );
        assert!(
            tools
                .prepare(
                    "run",
                    r#"{"command":"git push origin main","git_auth":true}"#,
                    &PrepareContext { guard: &guard },
                )
                .is_err(),
            "{config}"
        );
    }
}

#[test]
fn git_auth_requires_a_real_repository_folder() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join(".git"), "not a directory").unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    assert!(
        tools
            .prepare(
                "run",
                r#"{"command":"git push origin main","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .is_err()
    );
}

#[test]
fn git_auth_refuses_a_config_line_that_ends_with_a_backslash() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "# comment\n[Core]\n\trepositoryformatversion = 0\n[REMOTE \"origin\"]\n\turl = \"https://github.com/o/r.git\" # comment\n\tfetch = +refs/heads/*:refs/remotes/origin/*\\\n\n[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main\n",
    );
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let error = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap_err();
    assert!(error.contains("ends with a backslash"), "{error}");
}

#[test]
fn git_auth_accepts_a_clean_config_with_comments_and_quotes() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "# comment\n[Core]\n\trepositoryformatversion = 0\n[REMOTE \"origin\"]\n\turl = \"https://github.com/o/r.git\" # comment\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n\n[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/main\n",
    );
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    assert!(
        tools
            .prepare(
                "run",
                r#"{"command":"git push origin main","git_auth":true}"#,
                &PrepareContext { guard: &guard },
            )
            .is_ok()
    );
}

#[test]
fn git_auth_approval_names_the_root_repository_and_remote() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(
        call.display_target(),
        "[linux] git push origin main (uses your GitHub login)\nin .\nremote: https://github.com/o/r.git"
    );
}

#[test]
fn git_auth_approval_names_a_child_repository_and_its_remote() {
    let root = tempfile::tempdir().unwrap();
    let child = root.path().join("nested");
    std::fs::create_dir_all(child.join(".git")).unwrap();
    std::fs::write(
        child.join(".git/config"),
        "[remote \"origin\"]\n\turl = https://github.com/child/repo.git\n",
    )
    .unwrap();
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::new(Mutex::new(Vec::new())),
    });
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true,"cwd":"nested"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    assert_eq!(
        call.display_target(),
        "[linux] git push origin main (uses your GitHub login)\nin nested\nremote: https://github.com/child/repo.git"
    );
}

#[tokio::test]
async fn network_turning_off_after_prepare_does_not_read_token_or_run() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let reads = Arc::new(AtomicUsize::new(0));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::clone(&requests),
    });
    let network = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let network_for_provider = Arc::clone(&network);
    let runners = LinuxRunners {
        network_off: Arc::clone(&runner),
        network_on: runner,
    };
    let guard = PathGuard::new(root.path()).unwrap();
    let tools = RunTools::new(root.path().join("packs"))
        .unwrap()
        .with_linux_provider(
            Arc::new(move || Some(runners.clone())),
            Arc::new(TestCi),
            None,
            Arc::new(move |_| network_for_provider.load(Ordering::SeqCst)),
        )
        .with_git_credentials(Arc::new(CountingCredentials {
            reads: Arc::clone(&reads),
        }))
        .with_git_baseline(Arc::new(|| Ok(())));
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    network.store(false, Ordering::SeqCst);
    let error = execute(&tools, call, &guard).await.unwrap_err();
    assert!(error.contains(
        "The project network is off. Turn it on in Executors, then run the command again."
    ));
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    assert!(requests.lock().unwrap().is_empty());
}

fn capture_runner() -> (Arc<dyn LinuxRunnerLike>, Arc<Mutex<Vec<RunRequest>>>) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let runner: Arc<dyn LinuxRunnerLike> = Arc::new(CaptureRunner {
        requests: Arc::clone(&requests),
    });
    (runner, requests)
}

fn has_env(request: &RunRequest, name: &str, value: &str) -> bool {
    request
        .extra_env
        .iter()
        .any(|(key, found)| key == name && found == value)
}

#[tokio::test]
async fn login_run_pins_git_to_the_repository_the_host_checked() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    std::fs::create_dir_all(root.path().join("nested")).unwrap();
    let (runner, requests) = capture_runner();
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git push origin main","git_auth":true,"cwd":"nested"}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, call, &guard).await.unwrap();
    let request = requests.lock().unwrap().pop().unwrap();
    assert!(
        has_env(&request, "GIT_DIR", "/workspace/.git"),
        "{:?}",
        request.extra_env
    );
    assert!(
        has_env(&request, "GIT_COMMON_DIR", "/workspace/.git"),
        "{:?}",
        request.extra_env
    );
    assert!(
        has_env(&request, "GIT_WORK_TREE", "/workspace"),
        "{:?}",
        request.extra_env
    );
    assert!(
        !request
            .extra_env
            .iter()
            .any(|(key, _)| key == "GIT_CEILING_DIRECTORIES")
    );
}

#[tokio::test]
async fn clone_without_a_repository_runs_with_the_no_repository_ceiling() {
    let root = tempfile::tempdir().unwrap();
    let (runner, requests) = capture_runner();
    let (tools, guard) = wire_tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    let call = tools
        .prepare(
            "run",
            r#"{"command":"git clone https://github.com/o/r.git dest","git_auth":true}"#,
            &PrepareContext { guard: &guard },
        )
        .unwrap();
    execute(&tools, call, &guard).await.unwrap();
    let request = requests.lock().unwrap().pop().unwrap();
    assert!(
        has_env(&request, "GIT_CEILING_DIRECTORIES", "/"),
        "{:?}",
        request.extra_env
    );
    assert!(!request.extra_env.iter().any(|(key, _)| key == "GIT_DIR"));
}

#[test]
fn model_cannot_set_git_dir_for_a_login_run() {
    let root = tempfile::tempdir().unwrap();
    write_config(
        root.path(),
        "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n",
    );
    let (runner, _requests) = capture_runner();
    let (tools, guard) = tools(
        root.path(),
        runner,
        Arc::new(CountingCredentials {
            reads: Arc::new(AtomicUsize::new(0)),
        }),
        Arc::new(|| Ok(())),
    );
    for arguments in [
        r#"{"command":"git push origin main","git_auth":true,"GIT_DIR":"/x"}"#,
        r#"{"command":"GIT_DIR=/x git push origin main","git_auth":true}"#,
        r#"{"command":"git --git-dir=/x push origin main","git_auth":true}"#,
    ] {
        assert!(
            tools
                .prepare("run", arguments, &PrepareContext { guard: &guard })
                .is_err(),
            "{arguments}"
        );
    }
}
