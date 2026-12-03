//! Optional language-linter integration.

mod command;
mod parse;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::Finding;

pub use command::{LinterCommand, LinterOutput, LinterRunner, LinterSpec, LinterTool};

/// Maximum output retained from each stream of one linter invocation.
pub const MAX_LINTER_OUTPUT_BYTES: usize = 1024 * 1024;

/// Findings and the optional reason a linter was skipped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinterReport {
    /// Parsed linter findings.
    pub findings: Vec<Finding>,
    /// A non-fatal skip reason, if the tool was unavailable or failed.
    pub skipped: Option<String>,
}

/// Runs available linters and caches executable availability.
pub struct LinterSuite {
    available: Mutex<BTreeMap<LinterTool, bool>>,
}

impl Default for LinterSuite {
    fn default() -> Self {
        Self {
            available: Mutex::new(BTreeMap::new()),
        }
    }
}

impl LinterSuite {
    /// Creates an empty availability cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks for a tool by asking the injected runner to execute `command -v`.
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
        let command = LinterCommand {
            program: "command".to_owned(),
            args: vec!["-v".to_owned(), tool.program().to_owned()],
        };
        let available = runner
            .run(&command, working_dir)
            .is_ok_and(|output| output.exit_code == 0);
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
            return skipped(format!("{} is not available", tool.program()));
        }
        let command = tool.command(&paths);
        let output = match runner.run(&command, working_dir) {
            Ok(output) => output,
            Err(reason) => return skipped(format!("{} failed: {reason}", tool.program())),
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
                if tool == LinterTool::Clippy {
                    parsed
                        .findings
                        .retain(|finding| paths.contains(&finding.path));
                }
                LinterReport {
                    findings: parsed.findings,
                    skipped: parsed
                        .skipped
                        .map(|reason| format!("{}: {reason}", tool.program())),
                }
            }
            Err(reason) => skipped(format!(
                "{} output could not be parsed: {reason}",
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
            findings,
            skipped: (!skipped.is_empty()).then(|| skipped.join("; ")),
        }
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
mod tests {
    use super::{MAX_LINTER_OUTPUT_BYTES, cap_output};

    #[test]
    fn invalid_utf8_cap_uses_one_bounded_validation() {
        let output = cap_output(vec![0xff; MAX_LINTER_OUTPUT_BYTES + 1_048_576]);
        assert_eq!(output.len(), 0);
    }

    #[test]
    fn oversized_output_is_cut_to_the_cap() {
        let output = cap_output(vec![b'x'; MAX_LINTER_OUTPUT_BYTES + 1]);
        assert_eq!(output.len(), MAX_LINTER_OUTPUT_BYTES);
    }
}
