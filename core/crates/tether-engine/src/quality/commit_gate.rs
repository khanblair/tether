//! Commit gate: runs the quality registry and linters over staged changes.

#[cfg(test)]
#[path = "commit_gate_tests.rs"]
mod commit_gate_tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tether_quality::{
    Batch, FileChange, Finding, LinterRunner, LinterSuite, ProjectManifest, Registry, Severity,
};
use tether_vcs::{Repo, RepoError};

use crate::config;
use crate::tool_loop::git_tools::{CommitGate, CommitInput, GateFinding, GateSeverity};

use super::{TimedLinterRunner, config_table, default_global_config_path, display_path};

/// Adapts the quality registry and optional language linters to a commit gate.
pub struct QualityCommitGate {
    root: PathBuf,
    registry: Registry,
    linter: Option<Arc<dyn LinterRunner>>,
    linter_timeout: Duration,
    linter_path: Option<String>,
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
            linter_path: None,
        }
    }

    /// Adds a linter runner used for matching changed languages.
    #[must_use]
    pub fn with_linter(mut self, runner: Arc<dyn LinterRunner>, timeout: Duration) -> Self {
        self.linter = Some(runner);
        self.linter_timeout = timeout;
        self
    }

    /// Sets the executable search path used to find linters, instead of the process `PATH`.
    #[must_use]
    pub fn with_linter_path(mut self, path: impl Into<String>) -> Self {
        self.linter_path = Some(path.into());
        self
    }
}

impl CommitGate for QualityCommitGate {
    fn check(&self, input: &CommitInput) -> Vec<GateFinding> {
        let Ok(repo) = Repo::open(&self.root) else {
            return vec![index_error()];
        };
        let Ok(StagedChanges {
            changes,
            linter_paths,
            mismatched_paths,
        }) = staged_changes(&repo, input)
        else {
            return vec![index_error()];
        };
        let manifest = read_manifest(&self.root);
        let thresholds = read_thresholds(&self.root);
        let mut findings = self
            .registry
            .run(&Batch { files: changes }, &thresholds, &manifest);
        let mut skipped = None;
        if let Some(runner) = &self.linter {
            let runner = TimedLinterRunner::new(Arc::clone(runner), self.linter_timeout);
            let suite = self
                .linter_path
                .clone()
                .map_or_else(LinterSuite::new, LinterSuite::with_path);
            let report = suite.run_all(&linter_paths, &self.root, &runner);
            findings.extend(report.findings);
            skipped = report.skipped;
        }
        let mut output = findings.into_iter().map(gate_finding).collect::<Vec<_>>();
        if self.linter.is_some() {
            output.extend(mismatched_paths.into_iter().map(|path| GateFinding {
                severity: GateSeverity::Info,
                rule_id: "lint.skipped".to_owned(),
                path: display_path(&path),
                line: 0,
                message:
                    "linters skipped: the working copy differs from the staged copy".to_owned(),
            }));
        }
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

fn index_error() -> GateFinding {
    GateFinding {
        severity: GateSeverity::Block,
        rule_id: "quality.index_read".to_owned(),
        path: String::new(),
        line: 0,
        message: "Could not read the staged files for the commit gate.".to_owned(),
    }
}

/// The staged files of one commit and which of them the linters may read.
struct StagedChanges {
    changes: Vec<FileChange>,
    /// Paths whose working copy equals the staged copy.
    linter_paths: Vec<PathBuf>,
    /// Paths whose working copy differs from the staged copy.
    mismatched_paths: Vec<PathBuf>,
}

fn staged_changes(repo: &Repo, input: &CommitInput) -> Result<StagedChanges, RepoError> {
    let mut changes = Vec::new();
    let mut linter_paths = Vec::new();
    let mut mismatched_paths = Vec::new();
    for name in &input.changed_paths {
        let path = PathBuf::from(name);
        let new_bytes = repo.read_index_blob(name)?;
        let old_bytes = repo.read_head_blob(name)?;
        let working_bytes = worktree_bytes(repo.path(), &path);
        if new_bytes.is_some() && new_bytes == working_bytes {
            linter_paths.push(path.clone());
        } else if new_bytes != working_bytes {
            mismatched_paths.push(path.clone());
        }
        let old_text = old_bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        let new_text = new_bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        if old_text.is_some() || new_text.is_some() {
            changes.push(FileChange {
                path,
                old_text,
                new_text,
            });
        }
    }
    Ok(StagedChanges {
        changes,
        linter_paths,
        mismatched_paths,
    })
}

fn worktree_bytes(root: &Path, path: &Path) -> Option<Vec<u8>> {
    let full = root.join(path);
    std::fs::symlink_metadata(&full)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    std::fs::read(full).ok()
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
