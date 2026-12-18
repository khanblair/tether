//! Linux execution with optional one-call GitHub credentials.

use std::sync::Arc;
use std::time::Duration;

use super::super::RunReport;
use super::super::hints::{Failure, RunErrorKind, add_git_login_hint, next_step};
use super::protected_guard;
use super::run_support::{guest_cwd, run_blocking};
use super::{LinuxRunOptions, LinuxRunnerLike, RunContext, RunTools};
use tether_linux::{GuestEnvironment, RunCommand, RunRequest};
use tether_secrets::{Redactor, Secret};

impl RunTools {
    #[expect(
        clippy::too_many_lines,
        reason = "The Linux run keeps credential preparation and cleanup in one path."
    )]
    pub(super) async fn run_linux(
        &self,
        command: &str,
        cwd: &str,
        options: LinuxRunOptions,
        context: &RunContext<'_>,
    ) -> Result<RunReport, String> {
        let mut network = options
            .network_override
            .unwrap_or_else(|| (self.network_allowed)(&context.session_id));
        let runners = self.current_linux_runners().ok_or_else(|| {
            self.hinted(
                "Linux mode is not set up",
                RunErrorKind::LinuxNotSetUp,
                network,
            )
        })?;
        let runner = if network {
            runners.network_on
        } else {
            runners.network_off
        };
        let background_running = self
            .background
            .as_ref()
            .is_some_and(|background| background.has_running());
        if options.git_auth && background_running {
            return Err(self.hinted(
                super::git_config::GIT_AUTH_BACKGROUND_REFUSAL,
                RunErrorKind::GitAuthCommand,
                network,
            ));
        }
        let repository = if options.git_auth {
            self.verify_git_baseline(network)?;
            let info = super::git_config::check_with_background(
                &context.workspace,
                cwd,
                command,
                self.background
                    .as_ref()
                    .is_some_and(|background| background.has_running()),
            )
            .map_err(|error| self.hinted(error, RunErrorKind::GitAuthCommand, network))?;
            network = options
                .network_override
                .unwrap_or_else(|| (self.network_allowed)(&context.session_id));
            require_network_for_login(network)?;
            Some(info.repository)
        } else {
            None
        };
        let token = self.git_token(options.git_auth, network)?;
        let auth_scratch = self.auth_scratch(token.as_ref(), network)?;
        let token_file = auth_scratch
            .as_ref()
            .map(super::environment::AuthScratch::token_path);
        let redactor = github_redactor(token.as_ref());
        let request_command = self.request_command(command, options.git_auth, network)?;
        let mut extra_env = super::environment::extra_env(&self.git_identity, token_file);
        if let Some(repository) = &repository {
            extra_env.extend(super::environment::repository_env(repository));
        }
        let request = run_request(cwd, request_command, extra_env, options);
        let cancel = context.cancel.clone();
        let snapshot = protected_snapshot(context)?;
        let result = run_blocking(
            move |sink| run_with_auth_cleanup(runner, request, cancel, auth_scratch, sink),
            context,
            redactor.clone(),
        )
        .await
        .map_err(|error| {
            let error = redacted_error(&error, redactor.as_ref());
            self.hinted(error, RunErrorKind::LinuxFailed, network)
        });
        let result = protected_guard::finish(result, snapshot)?;
        Ok(self.finish_linux_output(result, command, options.git_auth, network))
    }

    fn auth_scratch(
        &self,
        token: Option<&Secret>,
        network: bool,
    ) -> Result<Option<super::environment::AuthScratch>, String> {
        token
            .map(|token| super::environment::AuthScratch::create(&self.packs_root, token))
            .transpose()
            .map_err(|_| {
                self.hinted(
                    "GitHub auth file could not be prepared",
                    RunErrorKind::LinuxFailed,
                    network,
                )
            })
    }

    fn request_command(
        &self,
        command: &str,
        git_auth: bool,
        network: bool,
    ) -> Result<RunCommand, String> {
        if git_auth {
            return super::git_auth::authenticated_argv(command)
                .map(RunCommand::Argv)
                .map_err(|error| self.hinted(error, RunErrorKind::GitAuthCommand, network));
        }
        Ok(RunCommand::Shell(command.into()))
    }

    fn git_token(&self, git_auth: bool, network: bool) -> Result<Option<Secret>, String> {
        if !git_auth {
            return Ok(None);
        }
        let provider = self.git_credentials.as_ref().ok_or_else(|| {
            self.hinted(
                "Sign in to GitHub in Settings first",
                RunErrorKind::GitLogin,
                network,
            )
        })?;
        provider.token().map(Some).map_err(|_| {
            self.hinted(
                "Sign in to GitHub in Settings first",
                RunErrorKind::GitLogin,
                network,
            )
        })
    }

    fn verify_git_baseline(&self, network: bool) -> Result<(), String> {
        let checker = self.git_baseline.as_ref().ok_or_else(|| {
            self.hinted(
                "Linux mode's git or its libraries were changed since they were installed, so the GitHub login is not given.",
                RunErrorKind::GitBaseline,
                network,
            )
        })?;
        checker().map_err(|_| {
            self.hinted(
                "Linux mode's git or its libraries were changed since they were installed, so the GitHub login is not given.",
                RunErrorKind::GitBaseline,
                network,
            )
        })
    }

    fn finish_linux_output(
        &self,
        mut result: RunReport,
        command: &str,
        git_auth: bool,
        network: bool,
    ) -> RunReport {
        add_git_login_hint(&mut result.output, command, git_auth);
        if !network && tether_linux::classify_network_failure(&result.output) {
            result.output.push('\n');
            result
                .output
                .push_str(&next_step(&Failure::NetworkOff, self.hint_context(network)));
        }
        result
    }
}

fn protected_snapshot(
    context: &RunContext<'_>,
) -> Result<Option<protected_guard::Snapshot>, String> {
    if context.protect_files {
        protected_guard::capture(&context.workspace).map(Some)
    } else {
        Ok(None)
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "The blocking runner closure owns every command resource until cleanup."
)]
fn run_with_auth_cleanup(
    runner: Arc<dyn LinuxRunnerLike>,
    request: RunRequest,
    cancel: tokio_util::sync::CancellationToken,
    auth_scratch: Option<super::environment::AuthScratch>,
    sink: &mut dyn tether_linux::OutputSink,
) -> Result<tether_linux::LinuxRunReport, tether_linux::LinuxError> {
    let result = runner.run(&request, sink, &cancel);
    if let Some(auth_scratch) = auth_scratch {
        auth_scratch.cleanup();
    }
    result
}

fn run_request(
    cwd: &str,
    command: RunCommand,
    extra_env: Vec<(String, String)>,
    options: LinuxRunOptions,
) -> RunRequest {
    RunRequest {
        command,
        cwd: guest_cwd(cwd),
        extra_env,
        environment: if options.git_auth {
            GuestEnvironment::GitAuth
        } else {
            GuestEnvironment::Default
        },
        timeout: Some(Duration::from_secs(options.timeout.unwrap_or(120))),
        output_cap_bytes: 1024 * 1024,
    }
}

fn require_network_for_login(network: bool) -> Result<(), String> {
    if network {
        Ok(())
    } else {
        Err(
            "The project network is off. Turn it on in Executors, then run the command again."
                .into(),
        )
    }
}

/// Hides any GitHub token in a run error when a redactor is set.
fn redacted_error(error: &str, redactor: Option<&Arc<Redactor>>) -> String {
    redactor.map_or(error.to_owned(), |redactor| redactor.redact_github(error))
}

fn github_redactor(token: Option<&Secret>) -> Option<Arc<Redactor>> {
    token.map(|token| {
        let mut redactor = Redactor::default();
        redactor.register_github_token(token);
        Arc::new(redactor)
    })
}
