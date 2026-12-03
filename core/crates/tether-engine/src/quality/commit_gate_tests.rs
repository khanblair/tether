use std::fs;
use std::sync::Arc;
use std::time::Duration;

use tether_quality::{LinterCommand, LinterOutput, LinterRunner};
use tether_vcs::{Identity, Repo};

use crate::tool_loop::git_tools::{CommitGate, CommitInput, GateSeverity};

use super::QualityCommitGate;

const CLEAN: &str = "fn ready() {}\n";

fn blocked() -> String {
    format!("fn ready() {{\n{}\n}}\n", "\n".repeat(53))
}

fn repo_with_baseline() -> (tempfile::TempDir, Repo) {
    let root = tempfile::tempdir().expect("tempdir");
    let repo = Repo::init(root.path(), "main").expect("init repo");
    fs::write(root.path().join("lib.rs"), CLEAN).expect("write baseline");
    repo.stage(&["lib.rs"]).expect("stage baseline");
    repo.commit(
        "baseline",
        &Identity {
            name: "Test".into(),
            email: "test@example.test".into(),
        },
    )
    .expect("commit baseline");
    fs::create_dir(root.path().join(".tether")).expect("config directory");
    fs::write(
        root.path().join(".tether/config.toml"),
        "[quality.severity]\n\"smell.function_length\" = \"block\"\n",
    )
    .expect("quality config");
    (root, repo)
}

fn input(repo: &Repo) -> CommitInput {
    CommitInput {
        message: "commit".into(),
        staged_diff: repo
            .diff(tether_vcs::DiffSpec::Staged)
            .expect("staged diff"),
        changed_paths: vec!["lib.rs".into()],
    }
}

#[test]
fn staged_blocking_content_still_blocks_after_worktree_fix() {
    let (root, repo) = repo_with_baseline();
    fs::write(root.path().join("lib.rs"), blocked()).expect("write blocked");
    repo.stage(&["lib.rs"]).expect("stage blocked");
    fs::write(root.path().join("lib.rs"), CLEAN).expect("fix worktree only");

    let findings = QualityCommitGate::new(root.path()).check(&input(&repo));

    assert!(findings.iter().any(|finding| {
        finding.rule_id == "smell.function_length" && finding.severity == GateSeverity::Block
    }));
}

#[test]
fn clean_staged_content_ignores_broken_worktree() {
    let (root, repo) = repo_with_baseline();
    fs::write(root.path().join("lib.rs"), "fn ready() { let x = 1; }\n")
        .expect("write clean change");
    repo.stage(&["lib.rs"]).expect("stage clean");
    fs::write(root.path().join("lib.rs"), blocked()).expect("break worktree only");

    let findings = QualityCommitGate::new(root.path()).check(&input(&repo));

    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
}

#[test]
fn staged_deletion_does_not_read_recreated_worktree_file() {
    let (root, repo) = repo_with_baseline();
    fs::remove_file(root.path().join("lib.rs")).expect("delete file");
    repo.stage(&["lib.rs"]).expect("stage deletion");
    fs::write(root.path().join("lib.rs"), blocked()).expect("recreate worktree file");

    let findings = QualityCommitGate::new(root.path()).check(&input(&repo));

    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
}

struct CountingLinter(std::sync::atomic::AtomicUsize);

impl LinterRunner for CountingLinter {
    fn run(
        &self,
        _command: &LinterCommand,
        _root: &std::path::Path,
    ) -> Result<LinterOutput, String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(LinterOutput {
            exit_code: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }
}

#[test]
fn identical_staged_and_worktree_content_keeps_quality_checks() {
    let (root, repo) = repo_with_baseline();
    fs::write(root.path().join("lib.rs"), blocked()).expect("write blocked");
    repo.stage(&["lib.rs"]).expect("stage blocked");
    let runner = Arc::new(CountingLinter(std::sync::atomic::AtomicUsize::new(0)));
    let gate =
        QualityCommitGate::new(root.path()).with_linter(runner.clone(), Duration::from_secs(1));
    let findings = gate.check(&input(&repo));

    assert!(
        findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.message.contains("working copy differs"))
    );
}

#[test]
fn differing_worktree_content_reports_skipped_linters() {
    let (root, repo) = repo_with_baseline();
    fs::write(root.path().join("lib.rs"), blocked()).expect("write blocked");
    repo.stage(&["lib.rs"]).expect("stage blocked");
    fs::write(root.path().join("lib.rs"), CLEAN).expect("fix worktree only");
    let runner = Arc::new(CountingLinter(std::sync::atomic::AtomicUsize::new(0)));
    let gate =
        QualityCommitGate::new(root.path()).with_linter(runner.clone(), Duration::from_secs(1));

    let findings = gate.check(&input(&repo));

    assert!(findings.iter().any(|finding| {
        finding.rule_id == "lint.skipped"
            && finding.path == "lib.rs"
            && finding.message == "linters skipped: the working copy differs from the staged copy"
    }));
    assert_eq!(runner.0.load(std::sync::atomic::Ordering::SeqCst), 0);
}
