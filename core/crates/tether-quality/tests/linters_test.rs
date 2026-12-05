//! Linter parsing and runner-injection tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tether_quality::{
    LinterCommand, LinterOutput, LinterRunner, LinterSuite, LinterTool, Severity,
};

struct FakeRunner {
    outputs: Vec<(String, LinterOutput)>,
    commands: Mutex<Vec<LinterCommand>>,
    tools: tempfile::TempDir,
}

impl FakeRunner {
    fn suite(&self) -> LinterSuite {
        LinterSuite::with_path(self.tools.path().to_string_lossy().into_owned())
    }
}

impl LinterRunner for FakeRunner {
    fn run(&self, command: &LinterCommand, _working_dir: &Path) -> Result<LinterOutput, String> {
        self.commands
            .lock()
            .expect("commands lock")
            .push(command.clone());
        self.outputs
            .iter()
            .find(|(program, _)| program == &command.program)
            .map(|(_, output)| output.clone())
            .ok_or_else(|| "missing fake output".to_owned())
    }
}

fn output(stdout: &str) -> LinterOutput {
    LinterOutput {
        exit_code: 1,
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

fn runner(outputs: Vec<(&str, &str)>) -> FakeRunner {
    let tools = tempfile::tempdir().expect("fake tools directory");
    for (program, _) in &outputs {
        create_tool(&tools.path().join(program));
    }
    FakeRunner {
        outputs: outputs
            .into_iter()
            .map(|(program, stdout)| (program.to_owned(), output(stdout)))
            .collect(),
        commands: Mutex::new(Vec::new()),
        tools,
    }
}

fn create_tool(path: &Path) {
    fs::write(path, "").expect("fake tool");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable mode");
    }
}

#[test]
fn parses_machine_output_for_each_supported_linter() {
    let root = Path::new("/workspace");
    let cases = [
        (
            LinterTool::Ruff,
            vec![PathBuf::from("main.py")],
            r#"[{"filename":"/workspace/main.py","code":"F401","message":"unused","location":{"row":3},"end_location":{"row":3}}]"#,
            "lint.host.ruff.F401",
            Severity::Block,
        ),
        (
            LinterTool::Eslint,
            vec![PathBuf::from("main.ts")],
            r#"[{"filePath":"/workspace/main.ts","messages":[{"ruleId":"no-any","severity":1,"line":4,"endLine":5,"message":"avoid any"}]}]"#,
            "lint.host.eslint.no-any",
            Severity::Warn,
        ),
        (
            LinterTool::Shellcheck,
            vec![PathBuf::from("run.sh")],
            r#"{"comments":[{"file":"/workspace/run.sh","line":2,"endLine":2,"level":"error","code":2086,"message":"quote this"}]}"#,
            "lint.host.shellcheck.2086",
            Severity::Block,
        ),
        (
            LinterTool::Clippy,
            vec![PathBuf::from("src/lib.rs")],
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"needless borrow","code":{"code":"clippy::needless_borrow"},"spans":[{"file_name":"/workspace/src/lib.rs","line_start":6,"line_end":6,"is_primary":true}]}}"#,
            "lint.host.clippy.clippy::needless_borrow",
            Severity::Warn,
        ),
        (
            LinterTool::Ktlint,
            vec![PathBuf::from("Main.kt")],
            "/workspace/Main.kt:8:4: Missing spacing (standard:spacing)",
            "lint.host.ktlint.spacing",
            Severity::Block,
        ),
    ];
    for (tool, paths, stdout, rule_id, severity) in cases {
        let runner = runner(vec![(tool.program(), stdout)]);
        let report = runner.suite().run(tool, &paths, root, &runner);
        assert_eq!(report.skipped, None, "{tool:?}");
        assert_eq!(report.findings[0].rule_id, rule_id);
        assert_eq!(report.findings[0].severity, severity);
        assert!(report.findings[0].line > 0);
    }
}

#[test]
fn all_matching_linter_findings_are_combined() {
    let runner = runner(vec![(
        "ruff",
        r#"[{"filename":"/workspace/main.py","code":"F401","message":"unused","location":{"row":2}}]"#,
    )]);
    let report = runner.suite().run_all(
        &[PathBuf::from("main.py")],
        Path::new("/workspace"),
        &runner,
    );
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule_id, "lint.host.ruff.F401");
    assert_eq!(report.skipped, None);
}

#[test]
fn unavailable_tools_are_skipped_and_availability_is_cached() {
    let runner = runner(Vec::new());
    let suite = runner.suite();
    let paths = [PathBuf::from("main.py")];
    assert!(!suite.available(LinterTool::Ruff, Path::new("/workspace"), &runner));
    assert!(!suite.available(LinterTool::Ruff, Path::new("/workspace"), &runner));
    assert!(runner.commands.lock().expect("commands lock").is_empty());
    create_tool(&runner.tools.path().join("ruff"));
    assert!(!suite.available(LinterTool::Ruff, Path::new("/workspace"), &runner));
    let report = suite.run(LinterTool::Ruff, &paths, Path::new("/workspace"), &runner);
    assert_eq!(report.findings, Vec::new());
    assert!(report.skipped.is_some());
}

#[test]
fn crashing_tools_and_oversized_output_are_non_fatal() {
    struct CrashingRunner;
    impl LinterRunner for CrashingRunner {
        fn run(
            &self,
            command: &LinterCommand,
            _working_dir: &Path,
        ) -> Result<LinterOutput, String> {
            match command.program.as_str() {
                "command" => Ok(LinterOutput {
                    exit_code: 0,
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                }),
                _ => Err("process crashed".to_owned()),
            }
        }
    }
    let fixture = runner(vec![("ruff", "")]);
    let report = fixture.suite().run(
        LinterTool::Ruff,
        &[PathBuf::from("main.py")],
        Path::new("/workspace"),
        &CrashingRunner,
    );
    assert!(report.skipped.is_some());
}

#[test]
fn clippy_runs_without_file_arguments_and_filters_other_files() {
    let runner = runner(vec![(
        "cargo",
        concat!(
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"changed","code":{"code":"clippy::needless_borrow"},"spans":[{"file_name":"/workspace/src/lib.rs","line_start":2,"is_primary":true}]}}"#,
            "\n",
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"other","code":{"code":"clippy::needless_borrow"},"spans":[{"file_name":"/workspace/src/main.rs","line_start":3,"is_primary":true}]}}"#
        ),
    )]);
    let report = runner.suite().run(
        LinterTool::Clippy,
        &[PathBuf::from("src/lib.rs")],
        Path::new("/workspace"),
        &runner,
    );
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].path, PathBuf::from("src/lib.rs"));
    let commands = runner.commands.lock().expect("commands lock");
    let command = commands
        .iter()
        .find(|command| command.program == "cargo")
        .expect("clippy command");
    assert_eq!(command.args, vec!["clippy", "--message-format=json"]);
}

#[test]
fn clippy_skips_a_bad_line_but_keeps_other_findings() {
    let runner = runner(vec![(
        "cargo",
        concat!(
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"first","code":{"code":"clippy::first"},"spans":[{"file_name":"/workspace/src/lib.rs","line_start":2,"is_primary":true}]}}"#,
            "\ncut line\n",
            r#"{"reason":"compiler-message","message":{"level":"warning","message":"last","code":{"code":"clippy::last"},"spans":[{"file_name":"/workspace/src/lib.rs","line_start":4,"is_primary":true}]}}"#
        ),
    )]);
    let report = runner.suite().run(
        LinterTool::Clippy,
        &[PathBuf::from("src/lib.rs")],
        Path::new("/workspace"),
        &runner,
    );
    assert_eq!(report.findings.len(), 2);
    assert_eq!(
        report.skipped.as_deref(),
        Some("host cargo: skipped 1 malformed clippy line(s)")
    );
}

#[test]
fn failed_linter_with_only_stderr_is_skipped_with_its_first_line() {
    struct FailureRunner;
    impl LinterRunner for FailureRunner {
        #[expect(
            clippy::excessive_nesting,
            reason = "The fake runner has two fixed process outcomes."
        )]
        fn run(
            &self,
            command: &LinterCommand,
            _working_dir: &Path,
        ) -> Result<LinterOutput, String> {
            if command.program != "command" {
                return Ok(LinterOutput {
                    exit_code: 1,
                    stdout: Vec::new(),
                    stderr: b"cargo failed\nsecond line".to_vec(),
                });
            }
            Ok(LinterOutput {
                exit_code: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }
    }
    let fixture = runner(vec![("cargo", "")]);
    let report = fixture.suite().run(
        LinterTool::Clippy,
        &[PathBuf::from("src/lib.rs")],
        Path::new("/workspace"),
        &FailureRunner,
    );
    assert_eq!(
        report.skipped.as_deref(),
        Some("cargo failed: cargo failed")
    );
}

#[test]
fn missing_eslint_rule_id_maps_to_unknown() {
    let runner = runner(vec![(
        "eslint",
        r#"[{"filePath":"/workspace/main.ts","messages":[{"severity":2,"line":4,"message":"parse failed"}]}]"#,
    )]);
    let report = runner.suite().run(
        LinterTool::Eslint,
        &[PathBuf::from("main.ts")],
        Path::new("/workspace"),
        &runner,
    );
    assert_eq!(report.findings[0].rule_id, "lint.host.eslint.unknown");
}
