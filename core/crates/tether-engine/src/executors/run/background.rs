use std::sync::Arc;

use super::run_support::guest_cwd;
use super::{LinuxRunnerLike, RunContext, RunTools};
use crate::executors::hints::{Failure, RunErrorKind, add_git_login_hint, next_step};
use crate::tool_loop::ToolOutput;
use tether_linux::{RunCommand, classify_network_failure};

impl RunTools {
    pub(super) async fn run_background(
        &self,
        command: String,
        cwd: String,
        network_override: Option<bool>,
        context: &RunContext<'_>,
    ) -> Result<ToolOutput, String> {
        let network =
            network_override.unwrap_or_else(|| (self.network_allowed)(&context.session_id));
        let manager = self
            .background
            .as_ref()
            .ok_or_else(|| {
                self.hinted(
                    "background processes are unavailable",
                    RunErrorKind::BackgroundUnavailable,
                    network,
                )
            })?
            .clone();
        let runner = self.background_runner(network)?;
        let request = tether_linux::RunRequest {
            command: RunCommand::Shell(command.clone()),
            cwd: guest_cwd(&cwd),
            extra_env: super::environment::extra_env(&self.git_identity, None),
            environment: tether_linux::GuestEnvironment::Default,
            timeout: None,
            // OutputRing is the only limit on retained output.
            // A per-run cap would stop log forwarding once reached.
            output_cap_bytes: usize::MAX,
        };
        let manager_command = command.clone();
        let mut result = tokio::task::spawn_blocking(move || {
            manager.start(runner, request, manager_command, cwd)
        })
        .await
        .map_err(|_| {
            self.hinted(
                "background process thread stopped",
                RunErrorKind::BackgroundStopped,
                network,
            )
        })?
        .map_err(|error| self.hinted(error, RunErrorKind::BackgroundFailed, network))?;
        self.add_network_hint(&mut result.first_output, network);
        add_git_login_hint(&mut result.first_output, &command, false);
        let port = result.port.map_or_else(
            || "port: not detected".into(),
            |port| format!("port: {port}\nurl: http://127.0.0.1:{port}/"),
        );
        Ok(ToolOutput {
            text: format!(
                "process: {}\n{}\noutput:\n{}",
                result.id, port, result.first_output
            ),
        })
    }

    fn background_runner(&self, network: bool) -> Result<Arc<dyn LinuxRunnerLike>, String> {
        let runners = self.current_linux_runners().ok_or_else(|| {
            self.hinted(
                "Linux mode is not set up",
                RunErrorKind::LinuxNotSetUp,
                network,
            )
        })?;
        Ok(if network {
            runners.network_on
        } else {
            runners.network_off
        })
    }

    fn add_network_hint(&self, output: &mut String, network: bool) {
        if !network && classify_network_failure(output) {
            output.push('\n');
            output.push_str(&next_step(&Failure::NetworkOff, self.hint_context(network)));
        }
    }
}
