//! Commands and injected process execution for language linters.

use std::path::{Path, PathBuf};

/// The language linters understood by the quality gate.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LinterTool {
    /// Ruff Python linter.
    Ruff,
    /// ESLint JavaScript and TypeScript linter.
    Eslint,
    /// ShellCheck shell linter.
    Shellcheck,
    /// Cargo Clippy JSON diagnostics.
    Clippy,
    /// Ktlint plain-text diagnostics.
    Ktlint,
}

impl LinterTool {
    /// Returns every supported linter.
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::Ruff,
            Self::Eslint,
            Self::Shellcheck,
            Self::Clippy,
            Self::Ktlint,
        ]
    }

    /// Returns the linter executable name.
    #[must_use]
    pub const fn program(self) -> &'static str {
        match self {
            Self::Ruff => "ruff",
            Self::Eslint => "eslint",
            Self::Shellcheck => "shellcheck",
            Self::Clippy => "cargo",
            Self::Ktlint => "ktlint",
        }
    }

    /// Returns the command and file matching specification for this tool.
    #[must_use]
    pub const fn spec(self) -> LinterSpec {
        match self {
            Self::Ruff => LinterSpec {
                tool: self,
                program: "ruff",
                args: &["check", "--output-format", "json"],
                extensions: &["py"],
            },
            Self::Eslint => LinterSpec {
                tool: self,
                program: "eslint",
                args: &["--format", "json"],
                extensions: &["js", "jsx", "mjs", "cjs", "ts", "tsx"],
            },
            Self::Shellcheck => LinterSpec {
                tool: self,
                program: "shellcheck",
                args: &["--format", "json1"],
                extensions: &["sh", "bash", "zsh"],
            },
            Self::Clippy => LinterSpec {
                tool: self,
                program: "cargo",
                args: &["clippy", "--message-format=json"],
                extensions: &["rs"],
            },
            Self::Ktlint => LinterSpec {
                tool: self,
                program: "ktlint",
                args: &["--reporter=plain"],
                extensions: &["kt", "kts"],
            },
        }
    }

    /// Returns the file extensions accepted by the linter.
    #[must_use]
    pub const fn extensions(self) -> &'static [&'static str] {
        self.spec().extensions
    }

    /// Returns the machine-readable command for a set of changed files.
    #[must_use]
    pub fn command(self, paths: &[PathBuf]) -> LinterCommand {
        self.spec().command(paths)
    }

    /// Reports whether a path belongs to this linter.
    #[must_use]
    pub fn matches_path(self, path: &Path) -> bool {
        self.spec().matches_path(path)
    }
}

/// A linter's executable, arguments, and file-extension matcher.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinterSpec {
    /// Tool represented by the specification.
    pub tool: LinterTool,
    /// Executable name.
    pub program: &'static str,
    /// Fixed machine-readable arguments.
    pub args: &'static [&'static str],
    /// Case-insensitive file extensions accepted by the tool.
    pub extensions: &'static [&'static str],
}

impl LinterSpec {
    /// Builds a command for the supplied file paths.
    #[must_use]
    pub fn command(self, paths: &[PathBuf]) -> LinterCommand {
        let mut args = self
            .args
            .iter()
            .map(|arg| (*arg).to_owned())
            .collect::<Vec<_>>();
        if self.tool != LinterTool::Clippy {
            args.extend(paths.iter().map(|path| path.to_string_lossy().into_owned()));
        }
        LinterCommand {
            program: self.program.to_owned(),
            args,
        }
    }

    /// Reports whether a path has one of the specification's extensions.
    #[must_use]
    pub fn matches_path(self, path: &Path) -> bool {
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            return false;
        };
        let extension = extension.to_ascii_lowercase();
        self.extensions.contains(&extension.as_str())
    }
}

/// A command passed to an injected linter runner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinterCommand {
    /// Executable name.
    pub program: String,
    /// Arguments in process order.
    pub args: Vec<String>,
}

/// Output from one completed command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinterOutput {
    /// Process exit code.
    pub exit_code: i32,
    /// Standard output bytes.
    pub stdout: Vec<u8>,
    /// Standard error bytes.
    pub stderr: Vec<u8>,
}

/// A process runner supplied by the sandbox or Linux executor.
pub trait LinterRunner: Send + Sync {
    /// Runs one command in a working directory.
    ///
    /// # Errors
    ///
    /// Returns a reason when the executor cannot start or complete the command.
    fn run(&self, command: &LinterCommand, working_dir: &Path) -> Result<LinterOutput, String>;

    /// Returns whether this runner can provide the requested linter.
    fn is_available(&self, tool: LinterTool, working_dir: &Path, search_path: &str) -> bool {
        let _ = working_dir;
        super::find_on_path(tool.program(), search_path).is_some()
    }

    /// Names the executor in quality findings.
    fn runner_name(&self) -> &'static str {
        "host"
    }
}
