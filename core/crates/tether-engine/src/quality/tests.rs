use std::fs;
use std::sync::Arc;
use std::time::Duration;

use tether_quality::{
    LinterCommand, LinterOutput, LinterRunner, SandboxExecutor, SandboxLinterRunner,
};
use tether_vcs::Repo;
use tether_workspace::PathGuard;

use crate::{CommitGate, CommitInput, GateSeverity};

use super::{QualityCommitGate, QualityGate, TimedLinterRunner, pending_change};

#[test]
fn gate_reports_a_function_over_the_default_limit() {
    let root = tempfile::tempdir().expect("tempdir");
    let text = format!("pub fn too_long(input: i32) {{\n{}\n}}\n", "\n".repeat(53));
    fs::write(root.path().join("lib.rs"), &text).expect("write source");
    let gate = std::sync::Arc::new(QualityGate::new(
        PathGuard::new(root.path()).expect("guard"),
    ));

    let report = gate
        .run_blocking(vec![pending_change("lib.rs".into(), None)])
        .expect("quality report");

    assert_eq!(report.skipped, 0);
    assert_eq!(report.report.counts.warn, 1);
    assert_eq!(report.report.findings[0].rule_id, "smell.function_length");
    assert_eq!(report.report.findings[0].line, 1);
}

#[test]
fn gate_reads_a_changed_quality_threshold_on_the_next_run() {
    let root = tempfile::tempdir().expect("tempdir");
    fs::write(
        root.path().join("lib.rs"),
        "pub fn short() {\n    let value = std::env::args().count();\n    drop(value);\n}\n",
    )
    .expect("write source");
    let gate = QualityGate::new(PathGuard::new(root.path()).expect("guard"));
    let change = pending_change("lib.rs".into(), None);
    let first = gate
        .run_blocking(vec![change.clone()])
        .expect("first report");
    assert_eq!(first.report.findings.len(), 0);
    fs::create_dir(root.path().join(".tether")).expect("config directory");
    fs::write(
        root.path().join(".tether/config.toml"),
        "[quality]\nfunction_lines = 1\n",
    )
    .expect("write config");
    let report = gate.run_blocking(vec![change]).expect("second report");
    assert_eq!(report.report.findings[0].rule_id, "smell.function_length");
}

struct FakeLinter {
    slow: bool,
}

struct FakeSandbox {
    installed: bool,
    timed_out: bool,
    stdout: Vec<u8>,
}

impl SandboxExecutor for FakeSandbox {
    fn has_program(&self, program: &str) -> bool {
        self.installed && program == "ruff"
    }

    fn run(
        &self,
        _command: &LinterCommand,
        _working_dir: &std::path::Path,
    ) -> Result<LinterOutput, String> {
        if self.timed_out {
            return Err("timed out".to_owned());
        }
        Ok(LinterOutput {
            exit_code: 1,
            stdout: self.stdout.clone(),
            stderr: Vec::new(),
        })
    }
}

fn sandbox_gate(root: &std::path::Path, sandbox: FakeSandbox) -> QualityGate {
    QualityGate::new(PathGuard::new(root).expect("guard")).with_linter(
        Arc::new(SandboxLinterRunner::new(Arc::new(sandbox))),
        Duration::from_secs(1),
    )
}

/// A folder with an executable `ruff` file, to use as the linter search path.
fn path_with_ruff() -> (tempfile::TempDir, String) {
    use std::os::unix::fs::PermissionsExt;
    let bin = tempfile::tempdir().expect("bin dir");
    let ruff = bin.path().join("ruff");
    fs::write(&ruff, "#!/bin/sh\n").expect("write ruff");
    fs::set_permissions(&ruff, fs::Permissions::from_mode(0o755)).expect("make executable");
    let path = bin.path().to_string_lossy().into_owned();
    (bin, path)
}

impl LinterRunner for FakeLinter {
    fn run(
        &self,
        _command: &LinterCommand,
        _working_dir: &std::path::Path,
    ) -> Result<LinterOutput, String> {
        if self.slow {
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(LinterOutput {
            exit_code: 1,
            stdout: br#"[{"code":"E501","filename":"sample.py","location":{"row":2,"column":1},"message":"line too long"}]"#.to_vec(),
            stderr: Vec::new(),
        })
    }
}

fn commit_input(path: &str) -> CommitInput {
    CommitInput {
        message: "Change staged files".to_owned(),
        staged_diff: String::new(),
        changed_paths: vec![path.to_owned()],
    }
}

#[test]
fn commit_gate_merges_available_linter_findings() {
    let root = tempfile::tempdir().expect("tempdir");
    let repo = Repo::init(root.path(), "main").expect("init repo");
    fs::write(root.path().join("sample.py"), "print('x')\n# line\n").expect("write source");
    repo.stage(&["sample.py"]).expect("stage source");
    let (_bin, path) = path_with_ruff();
    let gate = QualityCommitGate::new(root.path())
        .with_linter(Arc::new(FakeLinter { slow: false }), Duration::from_secs(1))
        .with_linter_path(path);
    let findings = gate.check(&commit_input("sample.py"));
    assert!(findings.iter().any(|finding| {
        finding.rule_id == "lint.host.ruff.E501" && finding.severity == GateSeverity::Block
    }));
}

#[test]
fn missing_linter_is_reported_as_an_info_skip() {
    let root = tempfile::tempdir().expect("tempdir");
    let repo = Repo::init(root.path(), "main").expect("init repo");
    fs::write(root.path().join("sample.py"), "print('x')\n").expect("write source");
    repo.stage(&["sample.py"]).expect("stage source");
    let empty = tempfile::tempdir().expect("empty path dir");
    let gate = QualityCommitGate::new(root.path())
        .with_linter(Arc::new(FakeLinter { slow: false }), Duration::from_secs(1))
        .with_linter_path(empty.path().to_string_lossy().into_owned());
    let findings = gate.check(&commit_input("sample.py"));
    assert!(findings.iter().any(|finding| {
        finding.rule_id == "lint.skipped" && finding.severity == GateSeverity::Info
    }));
}

#[test]
fn linter_timeout_becomes_a_skip_without_blocking() {
    let runner = TimedLinterRunner::new(
        Arc::new(FakeLinter { slow: true }),
        Duration::from_millis(1),
    );
    let output = runner.run(
        &LinterCommand {
            program: "ruff".to_owned(),
            args: Vec::new(),
        },
        std::path::Path::new("."),
    );
    assert_eq!(output, Err("timed out".to_owned()));
}

#[test]
fn sandbox_linter_findings_merge_with_quality_findings() {
    let root = tempfile::tempdir().expect("tempdir");
    fs::write(root.path().join("sample.py"), "print('x')\nvalue = 1\n").expect("write Python");
    fs::write(
        root.path().join("lib.rs"),
        format!("fn too_long() {{\n{}\n}}\n", "\n".repeat(53)),
    )
    .expect("write Rust");
    let gate = sandbox_gate(
        root.path(),
        FakeSandbox {
            installed: true,
            timed_out: false,
            stdout: br#"[{"code":"E501","filename":"sample.py","location":{"row":2,"column":1},"message":"line too long"}]"#.to_vec(),
        },
    );

    let report = gate
        .run_blocking(vec![
            pending_change("sample.py".into(), None),
            pending_change("lib.rs".into(), None),
        ])
        .expect("quality report");

    assert!(report.report.findings.iter().any(|finding| {
        finding.rule_id == "lint.sandbox.ruff.E501"
            && finding.path == std::path::Path::new("sample.py")
            && finding.line == 2
    }));
    assert!(
        report
            .report
            .findings
            .iter()
            .any(|finding| finding.rule_id == "smell.function_length")
    );
}

#[test]
fn missing_sandbox_pack_is_reported_as_unavailable() {
    let root = tempfile::tempdir().expect("tempdir");
    fs::write(root.path().join("sample.py"), "print('x')\n").expect("write Python");
    let gate = sandbox_gate(
        root.path(),
        FakeSandbox {
            installed: false,
            timed_out: false,
            stdout: Vec::new(),
        },
    );

    let report = gate
        .run_blocking(vec![pending_change("sample.py".into(), None)])
        .expect("quality report");

    assert!(report.report.findings.iter().any(|finding| {
        finding.rule_id == "lint.skipped"
            && finding.severity == tether_quality::Severity::Info
            && finding.message.contains("sandbox")
            && finding.message.contains("unavailable")
    }));
    assert!(!report.report.blocked);
}

#[test]
fn sandbox_linter_timeout_is_reported_without_blocking_the_edit() {
    let root = tempfile::tempdir().expect("tempdir");
    fs::write(root.path().join("sample.py"), "print('x')\n").expect("write Python");
    let gate = sandbox_gate(
        root.path(),
        FakeSandbox {
            installed: true,
            timed_out: true,
            stdout: Vec::new(),
        },
    );

    let report = gate
        .run_blocking(vec![pending_change("sample.py".into(), None)])
        .expect("quality report");

    assert!(report.report.findings.iter().any(|finding| {
        finding.rule_id == "lint.skipped" && finding.message.contains("timed out")
    }));
    assert!(!report.report.blocked);
}

#[test]
fn sandbox_linter_drops_findings_outside_changed_lines() {
    let root = tempfile::tempdir().expect("tempdir");
    let old = "line one\nline two\nline three\nline four\nline five\n";
    let new = "line one\nchanged\nline three\nline four\nline five\n";
    fs::write(root.path().join("sample.py"), new).expect("write Python");
    let gate = sandbox_gate(
        root.path(),
        FakeSandbox {
            installed: true,
            timed_out: false,
            stdout: br#"[{"code":"E501","filename":"sample.py","location":{"row":5,"column":1},"message":"unchanged line"}]"#.to_vec(),
        },
    );

    let report = gate
        .run_blocking(vec![pending_change(
            "sample.py".into(),
            Some(old.to_owned()),
        )])
        .expect("quality report");

    assert!(
        !report
            .report
            .findings
            .iter()
            .any(|finding| finding.rule_id.starts_with("lint."))
    );
}
