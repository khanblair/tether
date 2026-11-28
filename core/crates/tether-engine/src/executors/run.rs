//! The model-facing `run` tool and executor adapters.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{BackgroundProcesses, CiExecutor, CiRunRequest, LinuxRunnerLike, RunReport};
use crate::ToolHandler;
use crate::executors::hints::{
    Failure, HintContext, RunErrorKind, add_git_login_hint, next_step, run_failure, with_hint,
};
use crate::permissions::Effect;
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolOutput};
use serde_json::{Value, json};
use tether_linux::{LinuxRunner, RunCommand, RunRequest};
use tether_providers::{BoxFuture, ToolSpec};
use tether_sandbox::{ModuleCache, installed_programs};
use tether_types::{Executor, ProjectId, SessionId};
use tokio_util::sync::CancellationToken;

const OUTPUT_HEAD: usize = 4_000;
const OUTPUT_TAIL: usize = 12_000;

mod background;
mod dispatch;
mod environment;
mod run_support;
pub use environment::GitIdentityProvider;
pub use run_support::{ParsedRun, RunOutcome, parse_run_result};
use run_support::{format_result, guest_cwd, run_blocking, string};
/// Dependencies used by the `run` tool.
pub struct RunTools {
    packs_root: PathBuf,
    cache: Arc<ModuleCache>,
    linux_provider: LinuxRunnersProvider,
    linux_cache: Mutex<Option<LinuxRunners>>,
    ci: Arc<dyn CiExecutor>,
    ci_ready: bool,
    project_default: Option<Executor>,
    network_allowed: Arc<dyn Fn(&SessionId) -> bool + Send + Sync>,
    git_identity: GitIdentityProvider,
    project_id: Arc<dyn Fn(&SessionId) -> ProjectId + Send + Sync>,
    background: Option<Arc<BackgroundProcesses>>,
}

/// The Linux runners for projects with network access on or off.
#[derive(Clone)]
pub struct LinuxRunners {
    /// Runner with the project network disabled.
    pub network_off: Arc<dyn LinuxRunnerLike>,
    /// Runner with the project network enabled.
    pub network_on: Arc<dyn LinuxRunnerLike>,
}

/// Supplies Linux runners and rereads readiness for each tool call.
pub type LinuxRunnersProvider = Arc<dyn Fn() -> Option<LinuxRunners> + Send + Sync>;

struct RunContext<'a> {
    session_id: SessionId,
    tool_call_id: tether_types::ToolCallId,
    cancel: CancellationToken,
    sink: Option<&'a dyn crate::EventSink>,
    workspace: PathBuf,
}

type PreparedRun = (Value, String, String, Option<u64>, bool, super::Route);

impl RunTools {
    /// Creates a sandbox-only handler with CI left unconfigured.
    ///
    /// # Errors
    /// Returns an error when the Wasmtime engine cannot start.
    pub fn new(packs_root: PathBuf) -> Result<Self, String> {
        let cache = ModuleCache::new().map_err(|error| {
            let failure = run_failure(RunErrorKind::SandboxCacheFailed);
            with_hint(format!("{error:?}"), &failure, HintContext::default())
        })?;
        Ok(Self {
            packs_root,
            cache: Arc::new(cache),
            linux_provider: Arc::new(|| None),
            linux_cache: Mutex::new(None),
            ci: Arc::new(super::NotConfigured),
            ci_ready: false,
            project_default: None,
            network_allowed: Arc::new(|_| false),
            git_identity: Arc::new(|| None),
            project_id: Arc::new(|session| ProjectId::new(session.as_str())),
            background: None,
        })
    }

    /// Adds Linux, CI, project-default, and network dependencies to a handler.
    #[must_use]
    pub fn with_executors(
        self,
        linux: Option<Arc<LinuxRunner>>,
        ci: Arc<dyn CiExecutor>,
        project_default: Option<Executor>,
        network_allowed: Arc<dyn Fn(&SessionId) -> bool + Send + Sync>,
    ) -> Self {
        let runners = linux.map(|runner| {
            let runner: Arc<dyn LinuxRunnerLike> = runner;
            LinuxRunners {
                network_off: Arc::clone(&runner),
                network_on: runner,
            }
        });
        self.with_linux_provider(
            Arc::new(move || runners.clone()),
            ci,
            project_default,
            network_allowed,
        )
    }

    /// Adds a live Linux provider, CI, project-default, and network dependencies.
    #[must_use]
    pub fn with_linux_provider(
        mut self,
        linux_provider: LinuxRunnersProvider,
        ci: Arc<dyn CiExecutor>,
        project_default: Option<Executor>,
        network_allowed: Arc<dyn Fn(&SessionId) -> bool + Send + Sync>,
    ) -> Self {
        self.linux_provider = linux_provider;
        self.ci_ready = ci.is_configured();
        self.ci = ci;
        self.project_default = project_default;
        self.network_allowed = network_allowed;
        self
    }

    /// Adds separate Linux runners for network-off and network-on projects.
    #[must_use]
    pub fn with_network_runners(
        self,
        // (network-off runner, network-on runner)
        runners: (Option<Arc<LinuxRunner>>, Option<Arc<LinuxRunner>>),
        ci: Arc<dyn CiExecutor>,
        project_default: Option<Executor>,
        network_allowed: Arc<dyn Fn(&SessionId) -> bool + Send + Sync>,
    ) -> Self {
        let runners = match (runners.0, runners.1) {
            (Some(network_off), Some(network_on)) => Some(LinuxRunners {
                network_off: network_off as Arc<dyn LinuxRunnerLike>,
                network_on: network_on as Arc<dyn LinuxRunnerLike>,
            }),
            _ => None,
        };
        self.with_linux_provider(
            Arc::new(move || runners.clone()),
            ci,
            project_default,
            network_allowed,
        )
    }

    /// Supplies the project lookup used by remote executor requests.
    #[must_use]
    pub fn with_project_id(
        mut self,
        project_id: Arc<dyn Fn(&SessionId) -> ProjectId + Send + Sync>,
    ) -> Self {
        self.project_id = project_id;
        self
    }

    /// Attaches the process table owned by the current session.
    #[must_use]
    pub fn with_background_manager(mut self, background: Arc<BackgroundProcesses>) -> Self {
        self.background = Some(background);
        self
    }

    /// Returns current verified pack programs and executor readiness.
    #[must_use]
    pub fn availability(&self) -> super::Availability {
        super::Availability {
            sandbox_programs: installed_programs(&self.packs_root),
            linux_ready: self.current_linux_runners().is_some(),
            ci_ready: self.ci_ready,
        }
    }
}

impl ToolHandler for RunTools {
    fn specs(&self) -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: "run".into(),
            description: "Run a command through the router. Programs from installed runtime packs use the sandbox; npm, pip, cargo, git, shell pipelines, and background servers use Linux mode. For git use the git tools or run git in Linux mode, for GitHub use github_api, for a web page use web_fetch.".into(),
            input_schema_json: json!({
                "type":"object",
                "properties": {
                    "command":{"type":"string"},
                    "executor":{"type":"string","enum":["sandbox","linux","ci"]},
                    "cwd":{"type":"string"},
                    "timeout_seconds":{"type":"integer","minimum":1,"maximum":600},
                    "background":{"type":"boolean"}
                },
                "required":["command"],
                "additionalProperties":false
            }).to_string(),
        }]
    }

    fn prepare(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedCall, String> {
        let (mut payload, command, cwd, timeout, background, route) =
            self.prepare_payload(name, args_json, context)?;
        let target_command = route
            .argv
            .as_ref()
            .map_or_else(|| command.clone(), |argv| argv.join(" "));
        let payload_object = payload.as_object_mut().ok_or_else(|| {
            self.hinted(
                "tool arguments must be an object",
                RunErrorKind::ArgumentsNotObject,
                false,
            )
        })?;
        if let Some(entry) = payload_object.get_mut("cwd") {
            *entry = Value::String(cwd.clone());
        }
        payload_object.insert("_cwd".into(), Value::String(cwd));
        payload_object.insert(
            "_timeout".into(),
            timeout.map_or(Value::Null, |value| json!(value)),
        );
        payload_object.insert("_argv".into(), json!(route.argv));
        payload_object.insert("_reason".into(), Value::String(route.reason.clone()));
        payload_object.insert("_background".into(), Value::Bool(background));
        Ok(PreparedCall {
            tool: "run".into(),
            effect: if route.executor == Executor::Sandbox {
                Effect::RunSandbox
            } else {
                Effect::RunHost
            },
            target: target_command,
            executor: Some(route.executor),
            payload,
        })
    }

    fn execute<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> BoxFuture<'a, Result<ToolOutput, String>> {
        Box::pin(async move { self.execute_call(call, context).await })
    }
}

impl RunTools {
    pub(super) fn current_linux_runners(&self) -> Option<LinuxRunners> {
        let provided = (self.linux_provider)();
        let Ok(mut cache) = self.linux_cache.lock() else {
            return None;
        };
        if let Some(runners) = provided {
            return Some(cache.get_or_insert(runners).clone());
        }
        cache.take();
        None
    }

    async fn execute_call<'a>(
        &'a self,
        call: PreparedCall,
        context: ExecuteContext<'a>,
    ) -> Result<ToolOutput, String> {
        let run_context = RunContext {
            session_id: context.session_id.clone(),
            tool_call_id: context.tool_call_id.clone(),
            cancel: context.cancel.clone(),
            sink: context.sink,
            workspace: context.guard.root().to_owned(),
        };
        let executor = call.executor.ok_or_else(|| {
            self.hinted(
                "run executor was not selected",
                RunErrorKind::RunExecutorMissing,
                false,
            )
        })?;
        let command = string(&call.payload, "command")?;
        let cwd = string(&call.payload, "_cwd")?;
        let timeout = call.payload.get("_timeout").and_then(Value::as_u64);
        let background = call
            .payload
            .get("_background")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let output = match executor {
            Executor::Sandbox => self.run_sandbox(&call, cwd, timeout, &run_context).await?,
            Executor::Linux if background => {
                return self
                    .run_background(command.to_owned(), cwd.to_owned(), &run_context)
                    .await;
            }
            Executor::Linux => self.run_linux(command, cwd, timeout, &run_context).await?,
            Executor::Ci => self.run_ci(command, &run_context).await?,
        };
        Ok(ToolOutput {
            text: format_result(executor, &call, &output),
        })
    }

    async fn run_linux(
        &self,
        command: &str,
        cwd: &str,
        timeout: Option<u64>,
        context: &RunContext<'_>,
    ) -> Result<RunReport, String> {
        let network = (self.network_allowed)(&context.session_id);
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
        let request = RunRequest {
            command: RunCommand::Shell(command.into()),
            cwd: guest_cwd(cwd),
            extra_env: environment::extra_env(&self.git_identity),
            timeout: Some(Duration::from_secs(timeout.unwrap_or(120))),
            output_cap_bytes: 1024 * 1024,
        };
        let cancel = context.cancel.clone();
        let result = run_blocking(move |sink| runner.run(&request, sink, &cancel), context)
            .await
            .map_err(|error| self.hinted(error, RunErrorKind::LinuxFailed, network))?;
        let mut result = result;
        add_git_login_hint(&mut result.output, command);
        if !network && tether_linux::classify_network_failure(&result.output) {
            result.output.push('\n');
            result
                .output
                .push_str(&next_step(&Failure::NetworkOff, self.hint_context(network)));
        }
        Ok(result)
    }

    async fn run_ci(&self, command: &str, context: &RunContext<'_>) -> Result<RunReport, String> {
        let request = CiRunRequest {
            command: command.into(),
            project_id: (self.project_id)(&context.session_id),
            cancel: context.cancel.clone(),
        };
        self.ci.run(request, context.sink).await.map_err(|error| {
            let kind = match error {
                super::ExecutorError::NotConfigured => RunErrorKind::CiNotConfigured,
                super::ExecutorError::Failed(_) => RunErrorKind::CiFailed,
            };
            self.hinted(error.to_string(), kind, false)
        })
    }

    fn hint_context(&self, network_allowed: bool) -> HintContext {
        let availability = self.availability();
        HintContext {
            linux_ready: availability.linux_ready,
            network_allowed,
            ci_configured: availability.ci_ready,
        }
    }

    fn hinted(
        &self,
        message: impl Into<String>,
        kind: RunErrorKind,
        network_allowed: bool,
    ) -> String {
        let failure = run_failure(kind);
        self.hinted_failure(message, &failure, network_allowed)
    }

    fn hinted_failure(
        &self,
        message: impl Into<String>,
        failure: &Failure,
        network_allowed: bool,
    ) -> String {
        with_hint(message, failure, self.hint_context(network_allowed))
    }
}
#[cfg(test)]
mod environment_tests;
#[cfg(test)]
mod tests;
