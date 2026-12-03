//! Commit gate: runs the quality registry and linters over staged changes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use tether_quality::{
    Batch, FileChange, Finding, LinterRunner, LinterSuite, ProjectManifest, Registry, Severity,
};

use crate::config;
use crate::tool_loop::git_tools::{CommitGate, CommitInput, GateFinding, GateSeverity};

use super::{TimedLinterRunner, config_table, default_global_config_path, display_path};

/// Adapts the quality registry and optional language linters to a commit gate.
pub struct QualityCommitGate {
    root: PathBuf,
    registry: Registry,
    linter: Option<Arc<dyn LinterRunner>>,
    linter_timeout: Duration,
}

/// Drafts a short commit message from the staged diff and recent subjects.
#[must_use]
pub fn draft_commit_message(staged_diff: &str, recent_subjects: &[String]) -> String {
    let prefix = recent_subjects
        .iter()
        .filter_map(|subject| subject.split_once(':').map(|(prefix, _)| prefix.trim()))
        .find(|prefix| !prefix.is_empty())
        .unwrap_or("Update");
    let path = staged_diff
        .lines()
        .find_map(|line| line.strip_prefix("+++ b/"))
        .filter(|path| *path != "/dev/null")
        .unwrap_or("project files");
    format!("{prefix}: update {path}")
}

impl QualityCommitGate {
    /// Creates a gate that runs syntax rules and no external linters.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            registry: Registry::default(),
            linter: None,
            linter_timeout: Duration::from_secs(10),
        }
    }

    /// Adds a linter runner used for matching changed languages.
    #[must_use]
    pub fn with_linter(mut self, runner: Arc<dyn LinterRunner>, timeout: Duration) -> Self {
        self.linter = Some(runner);
        self.linter_timeout = timeout;
        self
    }
}

impl CommitGate for QualityCommitGate {
    fn check(&self, input: &CommitInput) -> Vec<GateFinding> {
        let changes = staged_changes(&self.root, input);
        let manifest = read_manifest(&self.root);
        let thresholds = read_thresholds(&self.root);
        let mut findings = self
            .registry
            .run(&Batch { files: changes }, &thresholds, &manifest);
        let mut skipped = None;
        if let Some(runner) = &self.linter {
            let runner = TimedLinterRunner::new(Arc::clone(runner), self.linter_timeout);
            let report = LinterSuite::new().run_all(
                &input
                    .changed_paths
                    .iter()
                    .map(PathBuf::from)
                    .collect::<Vec<_>>(),
                &self.root,
                &runner,
            );
            findings.extend(report.findings);
            skipped = report.skipped;
        }
        let mut output = findings.into_iter().map(gate_finding).collect::<Vec<_>>();
        if let Some(reason) = skipped {
            output.push(GateFinding {
                severity: GateSeverity::Info,
                rule_id: "lint.skipped".to_owned(),
                path: String::new(),
                line: 0,
                message: reason,
            });
        }
        output
    }
}

fn gate_finding(finding: Finding) -> GateFinding {
    GateFinding {
        severity: match finding.severity {
            Severity::Info => GateSeverity::Info,
            Severity::Warn => GateSeverity::Warn,
            Severity::Block => GateSeverity::Block,
        },
        rule_id: finding.rule_id,
        path: display_path(&finding.path),
        line: finding.line,
        message: finding.message,
    }
}

fn staged_changes(root: &Path, input: &CommitInput) -> Vec<FileChange> {
    input
        .changed_paths
        .iter()
        .filter_map(|path| {
            let path = PathBuf::from(path);
            let new_path = root.join(&path);
            let new_text = std::fs::read(&new_path)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok());
            let old_text = staged_old_text(root, &path);
            (new_text.is_some() || old_text.is_some()).then_some(FileChange {
                path,
                old_text,
                new_text,
            })
        })
        .collect()
}

fn staged_old_text(root: &Path, path: &Path) -> Option<String> {
    let output = Command::new("git")
        .arg("show")
        .arg(format!("HEAD:{}", path.display()))
        .current_dir(root)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8(output.stdout).ok())
        .flatten()
}

fn read_manifest(root: &Path) -> ProjectManifest {
    let read = |relative: &str| {
        let bytes = std::fs::read(root.join(relative)).ok()?;
        (bytes.len() <= 256 * 1024)
            .then(|| String::from_utf8(bytes).ok())
            .flatten()
    };
    tether_quality::manifest_from_files(&read)
}

fn read_thresholds(root: &Path) -> tether_quality::Thresholds {
    let (global, _) = config::load_global(&default_global_config_path(root));
    let (project, _) = config::load_project(root, false);
    let (thresholds, _) = tether_quality::Thresholds::merge(
        &config_table(&global.quality),
        &config_table(&project.quality),
    );
    thresholds
}
