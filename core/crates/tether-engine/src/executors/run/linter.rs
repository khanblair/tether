//! Sandbox-backed language-linter execution.

use std::path::Path;
use std::sync::Arc;

use tether_quality::{LinterCommand, LinterOutput, SandboxExecutor};
use tether_sandbox::{OutputSink, RunOutcome, SandboxRunner};
use tether_types::{SessionId, ToolCallId};
use tokio_util::sync::CancellationToken;

use super::{RunContext, RunTools};

#[derive(Default)]
struct LinterOutputSink {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl OutputSink for LinterOutputSink {
    fn stdout(&mut self, bytes: &[u8]) {
        self.stdout.extend_from_slice(bytes);
    }

    fn stderr(&mut self, bytes: &[u8]) {
        self.stderr.extend_from_slice(bytes);
    }
}

impl SandboxExecutor for RunTools {
    fn has_program(&self, program: &str) -> bool {
        tether_sandbox::installed_programs(&self.packs_root).contains(program)
    }

    fn run(&self, command: &LinterCommand, working_dir: &Path) -> Result<LinterOutput, String> {
        let mut argv = vec![command.program.clone()];
        argv.extend(command.args.clone());
        let context = RunContext {
            session_id: SessionId::new("quality"),
            tool_call_id: ToolCallId::new("quality"),
            cancel: CancellationToken::new(),
            sink: None,
            workspace: working_dir.to_owned(),
            protect_files: false,
        };
        let spec = self.sandbox_spec(&argv, "", Some(10), &context)?;
        let mut sink = LinterOutputSink::default();
        let report = SandboxRunner::new(Arc::clone(&self.cache))
            .run(&spec, &mut sink, &context.cancel)
            .map_err(|error| format!("sandbox runner failed: {error:?}"))?;
        let exit_code = match report.outcome {
            RunOutcome::Exited(code) => code,
            RunOutcome::Trapped(_) => 1,
            RunOutcome::TimedOut => return Err("timed out".to_owned()),
            RunOutcome::Cancelled => return Err("cancelled".to_owned()),
            RunOutcome::OutOfMemory => return Err("out of memory".to_owned()),
        };
        Ok(LinterOutput {
            exit_code,
            stdout: sink.stdout,
            stderr: sink.stderr,
        })
    }
}
