//! Optional language-linter integration.

mod command;
mod parse;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::{Batch, Finding, changed_lines};

pub use command::{LinterCommand, LinterOutput, LinterRunner, LinterSpec, LinterTool};

/// Maximum output retained from each stream of one linter invocation.
pub const MAX_LINTER_OUTPUT_BYTES: usize = 1024 * 1024;
/// Maximum findings retained from all language linters in one batch.
pub const MAX_LINTER_FINDINGS: usize = 50;

/// Findings and the optional reason a linter was skipped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinterReport {
    /// Parsed linter findings.
    pub findings: Vec<Finding>,
    /// A non-fatal skip reason, if the tool was unavailable or failed.
    pub skipped: Option<String>,
}

/// Runs commands through the sandbox executor and reports pack availability.
pub trait SandboxExecutor: Send + Sync {
    /// Returns whether a verified pack provides a program.
    fn has_program(&self, program: &str) -> bool;

    /// Runs one command in the guarded workspace.
    ///
    /// # Errors
    /// Returns an error when the sandbox cannot start or complete the command.
    fn run(&self, command: &LinterCommand, working_dir: &Path) -> Result<LinterOutput, String>;
}

/// Linter runner backed by a sandbox executor.
pub struct SandboxLinterRunner {
    executor: std::sync::Arc<dyn SandboxExecutor>,
}

impl SandboxLinterRunner {
    /// Creates a runner over a sandbox executor.
    #[must_use]
    pub fn new(executor: std::sync::Arc<dyn SandboxExecutor>) -> Self {
        Self { executor }
    }
}

impl LinterRunner for SandboxLinterRunner {
    fn run(&self, command: &LinterCommand, working_dir: &Path) -> Result<LinterOutput, String> {
        self.executor.run(command, working_dir)
    }

    fn is_available(&self, tool: LinterTool, _working_dir: &Path, _search_path: &str) -> bool {
        self.executor.has_program(tool.program())
    }

    fn runner_name(&self) -> &'static str {
        "sandbox"
    }
}

/// Runs available linters and caches executable availability.
pub struct LinterSuite {
    available: Mutex<BTreeMap<LinterTool, bool>>,
    path: String,
}

impl Default for LinterSuite {
    fn default() -> Self {
        Self {
            available: Mutex::new(BTreeMap::new()),
            path: std::env::var_os("PATH")
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }
}

impl LinterSuite {
    /// Creates an empty availability cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty availability cache with an explicit executable path.
    #[must_use]
    pub fn with_path(path: impl Into<String>) -> Self {
        Self {
            available: Mutex::new(BTreeMap::new()),
            path: path.into(),
        }
    }

    /// Checks for a tool on the configured executable path.
    pub fn available(
        &self,
        tool: LinterTool,
        working_dir: &Path,
        runner: &dyn LinterRunner,
    ) -> bool {
        if let Ok(cache) = self.available.lock()
            && let Some(value) = cache.get(&tool)
        {
            return *value;
        }
        let available = runner.is_available(tool, working_dir, &self.path);
        if let Ok(mut cache) = self.available.lock() {
            cache.insert(tool, available);
        }
        available
    }

    /// Runs one linter for matching changed paths.
    pub fn run(
        &self,
        tool: LinterTool,
        paths: &[PathBuf],
        working_dir: &Path,
        runner: &dyn LinterRunner,
    ) -> LinterReport {
        let paths: Vec<_> = paths
            .iter()
            .filter(|path| tool.matches_path(path))
            .cloned()
            .collect();
        if paths.is_empty() {
            return LinterReport {
                findings: Vec::new(),
                skipped: None,
            };
        }
        if !self.available(tool, working_dir, runner) {
            return skipped(format!(
                "{} {} is unavailable",
                runner.runner_name(),
                tool.program()
            ));
        }
        let command = tool.command(&paths);
        let output = match runner.run(&command, working_dir) {
            Ok(output) => output,
            Err(reason) => {
                return skipped(format!(
                    "{} {} failed: {reason}",
                    runner.runner_name(),
                    tool.program()
                ));
            }
        };
        let stdout = cap_output(output.stdout);
        let stderr = cap_output(output.stderr);
        if output.exit_code != 0 && stdout.is_empty() && !stderr.is_empty() {
            let reason = String::from_utf8_lossy(&stderr);
            let first_line = reason.lines().next().unwrap_or("unknown failure");
            return skipped(format!("{} failed: {first_line}", tool.program()));
        }
        match parse::parse_output(tool, &stdout, working_dir) {
            Ok(mut parsed) => {
                parsed
                    .findings
                    .retain(|finding| paths.contains(&finding.path));
                for finding in &mut parsed.findings {
                    let rule = finding
                        .rule_id
                        .strip_prefix("lint.")
                        .unwrap_or(&finding.rule_id);
                    finding.rule_id = format!("lint.{}.{}", runner.runner_name(), rule);
                }
                LinterReport {
                    findings: parsed.findings,
                    skipped: parsed.skipped.map(|reason| {
                        format!("{} {}: {reason}", runner.runner_name(), tool.program())
                    }),
                }
            }
            Err(reason) => skipped(format!(
                "{} {} output could not be parsed: {reason}",
                runner.runner_name(),
                tool.program()
            )),
        }
    }

    /// Runs every supported linter and combines its findings.
    pub fn run_all(
        &self,
        paths: &[PathBuf],
        working_dir: &Path,
        runner: &dyn LinterRunner,
    ) -> LinterReport {
        let mut findings = Vec::new();
        let mut skipped = Vec::new();
        for tool in LinterTool::all() {
            let report = self.run(tool, paths, working_dir, runner);
            findings.extend(report.findings);
            if let Some(reason) = report.skipped {
                skipped.push(reason);
            }
        }
        LinterReport {
            findings: findings.into_iter().take(MAX_LINTER_FINDINGS).collect(),
            skipped: (!skipped.is_empty()).then(|| skipped.join("; ")),
        }
    }

    /// Runs linters over a batch and keeps findings in changed line ranges.
    pub fn run_all_for_batch(
        &self,
        batch: &Batch,
        working_dir: &Path,
        runner: &dyn LinterRunner,
    ) -> LinterReport {
        let paths = batch
            .files
            .iter()
            .filter(|file| file.new_text.is_some())
            .map(|file| file.path.clone())
            .collect::<Vec<_>>();
        let mut report = self.run_all(&paths, working_dir, runner);
        report.findings.retain(|finding| {
            let Some(file) = batch.files.iter().find(|file| file.path == finding.path) else {
                return false;
            };
            let ranges = changed_lines(file.old_text.as_deref(), file.new_text.as_deref());
            ranges
                .iter()
                .any(|range| *range.start() <= finding.end_line && *range.end() >= finding.line)
        });
        report
    }
}

fn find_on_path(program: &str, path: &str) -> Option<PathBuf> {
    if program.contains('/') || program.contains('\\') {
        return executable_file(Path::new(program)).then(|| PathBuf::from(program));
    }
    if path.is_empty() {
        return None;
    }
    std::env::split_paths(path)
        .map(|directory| directory.join(program))
        .find(|candidate| executable_file(candidate))
}

fn executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn cap_output(mut output: Vec<u8>) -> Vec<u8> {
    if output.len() <= MAX_LINTER_OUTPUT_BYTES {
        return output;
    }
    output.truncate(MAX_LINTER_OUTPUT_BYTES);
    if let Err(error) = std::str::from_utf8(&output) {
        output.truncate(error.valid_up_to());
    }
    output
}

fn skipped(reason: String) -> LinterReport {
    LinterReport {
        findings: Vec::new(),
        skipped: Some(reason),
    }
}

#[cfg(test)]
#[path = "linters_tests.rs"]
mod tests;
