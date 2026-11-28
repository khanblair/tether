//! Run preparation and sandbox dispatch.

use std::sync::Arc;
use std::time::Duration;

use super::super::hints::{Failure, RunErrorKind};
use super::super::router::{Route, RouteInput, Router, route_failure};
use super::run_support::{
    append_user_args, guest_cwd, parse_cwd, parse_executor, parse_timeout, run_blocking,
};
use super::{PreparedRun, RunContext, RunTools};
use crate::tool_loop::{PrepareContext, PreparedCall};
use serde_json::Value;
use tether_sandbox::{ExtraMount, RunLimits, RunSpec, SandboxRunner, program_for};
use tether_types::Executor;

impl RunTools {
    pub(super) fn prepare_payload(
        &self,
        name: &str,
        args_json: &str,
        context: &PrepareContext<'_>,
    ) -> Result<PreparedRun, String> {
        self.validate_name(name)?;
        let value = self.parse_value(args_json)?;
        let object = self.parse_object(&value)?;
        let command = self.parse_command(object)?;
        let requested = object.get("executor").map(parse_executor).transpose()?;
        let cwd = parse_cwd(object, context)?;
        let timeout = parse_timeout(object)?;
        let background = self.parse_background(object)?;
        self.validate_background(background, requested)?;
        let route = self.route(&command, requested)?;
        self.validate_background_route(background, route.executor)?;
        Ok((value, command, cwd, timeout, background, route))
    }

    fn validate_name(&self, name: &str) -> Result<(), String> {
        if name == "run" {
            Ok(())
        } else {
            Err(self.hinted("unknown tool", RunErrorKind::UnknownTool, false))
        }
    }

    fn parse_value(&self, args_json: &str) -> Result<Value, String> {
        serde_json::from_str(args_json)
            .map_err(|_| self.hinted("invalid JSON arguments", RunErrorKind::InvalidJson, false))
    }

    fn parse_object<'a>(
        &self,
        value: &'a Value,
    ) -> Result<&'a serde_json::Map<String, Value>, String> {
        let object = value.as_object().ok_or_else(|| {
            self.hinted(
                "tool arguments must be an object",
                RunErrorKind::ArgumentsNotObject,
                false,
            )
        })?;
        let allowed = [
            "command",
            "executor",
            "cwd",
            "timeout_seconds",
            "background",
        ];
        if object.keys().any(|key| !allowed.contains(&key.as_str())) {
            return Err(self.hinted("unknown run argument", RunErrorKind::UnknownArgument, false));
        }
        Ok(object)
    }

    fn parse_command(&self, object: &serde_json::Map<String, Value>) -> Result<String, String> {
        object
            .get("command")
            .and_then(Value::as_str)
            .filter(|command| !command.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                self.hinted(
                    "command must be a non-empty string",
                    RunErrorKind::EmptyCommand,
                    false,
                )
            })
    }

    fn parse_background(&self, object: &serde_json::Map<String, Value>) -> Result<bool, String> {
        let Some(value) = object.get("background") else {
            return Ok(false);
        };
        value.as_bool().ok_or_else(|| {
            self.hinted(
                "background must be a boolean",
                RunErrorKind::InvalidBackgroundArgument,
                false,
            )
        })
    }

    fn validate_background(
        &self,
        background: bool,
        requested: Option<Executor>,
    ) -> Result<(), String> {
        if background && requested.is_some_and(|executor| executor != Executor::Linux) {
            return Err(self.hinted(
                "background runs need Linux mode",
                RunErrorKind::BackgroundNeedsLinux,
                false,
            ));
        }
        Ok(())
    }

    fn route(&self, command: &str, requested: Option<Executor>) -> Result<Route, String> {
        Router::route(&RouteInput {
            command: command.into(),
            requested,
            project_default: self.project_default,
            availability: self.availability(),
        })
        .map_err(|error| {
            let failure = route_failure(&error);
            self.hinted_failure(error.to_string(), &failure, false)
        })
    }

    fn validate_background_route(
        &self,
        background: bool,
        executor: Executor,
    ) -> Result<(), String> {
        if background && executor != Executor::Linux {
            return Err(self.hinted(
                "background runs need Linux mode",
                RunErrorKind::BackgroundNeedsLinux,
                false,
            ));
        }
        Ok(())
    }

    pub(super) async fn run_sandbox(
        &self,
        call: &PreparedCall,
        cwd: &str,
        timeout: Option<u64>,
        context: &RunContext<'_>,
    ) -> Result<super::RunReport, String> {
        let argv = self.sandbox_argv(call)?;
        let spec = self.sandbox_spec(&argv, cwd, timeout, context)?;
        let cancel = context.cancel.clone();
        let runner = SandboxRunner::new(Arc::clone(&self.cache));
        run_blocking(move |sink| runner.run(&spec, sink, &cancel), context)
            .await
            .map_err(|error| self.hinted(error, RunErrorKind::SandboxRunFailed, false))
    }

    fn sandbox_argv(&self, call: &PreparedCall) -> Result<Vec<String>, String> {
        let values = call
            .payload
            .get("_argv")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                self.hinted(
                    "sandbox argv was not prepared",
                    RunErrorKind::SandboxArgvNotPrepared,
                    false,
                )
            })?;
        values
            .iter()
            .map(|value| self.sandbox_argument(value))
            .collect()
    }

    fn sandbox_argument(&self, value: &Value) -> Result<String, String> {
        value.as_str().map(str::to_owned).ok_or_else(|| {
            self.hinted(
                "sandbox argv is invalid",
                RunErrorKind::SandboxArgvInvalid,
                false,
            )
        })
    }

    fn sandbox_spec(
        &self,
        argv: &[String],
        cwd: &str,
        timeout: Option<u64>,
        context: &RunContext<'_>,
    ) -> Result<RunSpec, String> {
        let program = argv.first().ok_or_else(|| {
            self.hinted(
                "sandbox command is empty",
                RunErrorKind::SandboxCommandEmpty,
                false,
            )
        })?;
        let pack = program_for(&self.packs_root, program).map_err(|error| {
            let failure = Failure::SandboxMissingPack {
                program: program.clone(),
            };
            self.hinted_failure(error.to_string(), &failure, false)
        })?;
        let (module_bytes, prefix, mounts, env) =
            pack.run_spec_parts(program).map_err(|error| {
                self.hinted(error.to_string(), RunErrorKind::SandboxSpecFailed, false)
            })?;
        let module = self.cache.load(&module_bytes).map_err(|error| {
            self.hinted(
                format!("{error:?}"),
                RunErrorKind::SandboxCacheFailed,
                false,
            )
        })?;
        let workspace = self.sandbox_workspace(context)?;
        Ok(RunSpec {
            module,
            argv: append_user_args(prefix, argv),
            workspace,
            cwd: guest_cwd(cwd),
            pack_root: pack.root().to_owned(),
            extra_mounts: mounts
                .into_iter()
                .map(|mount| ExtraMount {
                    host: pack.root().join(mount.path),
                    guest: mount.guest,
                })
                .collect(),
            extra_env: env,
            limits: RunLimits {
                timeout: Duration::from_secs(timeout.unwrap_or(60)),
                ..RunLimits::default()
            },
        })
    }

    fn sandbox_workspace(
        &self,
        context: &RunContext<'_>,
    ) -> Result<tether_sandbox::WasiContextSpec, String> {
        tether_sandbox::WasiContextSpec::new(&context.workspace).map_err(|error| {
            self.hinted(
                format!("sandbox workspace failed: {error:?}"),
                RunErrorKind::SandboxWorkspaceFailed,
                false,
            )
        })
    }
}
