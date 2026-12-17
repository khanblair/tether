//! The provider and tool exchange loop for one turn.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tether_providers::{ChatProvider, ChatRequest, StopReason};
use tether_types::{
    CoreError, CoreEvent, PermissionMode, SessionStatus, ToolCallStatus, UsageSnapshot,
};

use super::execution::{execute_call, save_cancelled_calls};
use super::offload::{ToolResultOptions, append_tool_result};
use super::streak::FailureStreak;
use super::stream::response;
use super::{
    AskInput, LoopOptions, MAX_EXCHANGES, NetworkInput, PrepareContext, ToolLoop, ToolLoopContext,
    ToolLoopResult, cancelled, fence_last_result, invalid, now_ms, set_status, storage_error,
};
use crate::executors::{RunOutcome, parse_run_result};
use crate::permissions::{self, Decision, PermissionRequest};

mod response_message;
use response_message::save_response;

impl ToolLoop {
    #[expect(
        clippy::too_many_lines,
        clippy::excessive_nesting,
        clippy::cognitive_complexity,
        reason = "the exchange loop keeps response and tool ordering visible"
    )]
    pub(super) async fn run_inner(
        &self,
        provider: Arc<dyn ChatProvider>,
        mut request: ChatRequest,
        context: &mut ToolLoopContext<'_>,
        mut options: LoopOptions<'_>,
    ) -> Result<ToolLoopResult, CoreError> {
        let turn = options.turn;
        let limits = options.limits;
        let usage_target = &mut options.usage_target;
        request.tools = self.specs();
        let mut usage = UsageSnapshot::default();
        let mut failure_streak = FailureStreak::default();
        let mut tool_calls = 0;
        for exchange in 1..=limits.max_exchanges {
            if limits
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                return Err(invalid("explore wall-clock limit reached"));
            }
            if let Some(budget) = turn.budget {
                if let Some(target) = usage_target.as_mut() {
                    let check_target = crate::budget::CheckTarget {
                        session: &target.session,
                        sink: target.sink,
                        cancel: &context.cancel,
                    };
                    budget
                        .check(&mut *target.store, check_target, now_ms())
                        .await?;
                } else {
                    let session = context
                        .store
                        .load_session(context.session_id)
                        .map_err(|_| storage_error())?
                        .ok_or_else(storage_error)?;
                    let sink = context.sink.ok_or_else(storage_error)?;
                    let check_target = crate::budget::CheckTarget {
                        session: &session,
                        sink,
                        cancel: &context.cancel,
                    };
                    budget
                        .check(&mut *context.store, check_target, now_ms())
                        .await?;
                }
            }
            let price = if let Some(target) = usage_target.as_ref() {
                crate::usage::model_price(
                    target.store,
                    target.session.provider,
                    &target.session.model_id,
                )
                .map_err(|_| storage_error())?
            } else {
                let session = context
                    .store
                    .load_session(context.session_id)
                    .map_err(|_| storage_error())?
                    .ok_or_else(storage_error)?;
                crate::usage::model_price(context.store, session.provider, &session.model_id)
                    .map_err(|_| storage_error())?
            };
            let mut response = response(
                Arc::clone(&provider),
                request.clone(),
                context,
                turn.options,
                price,
            )
            .await?;
            for call in &mut response.calls {
                self.registry
                    .canonical_name(&call.name)
                    .clone_into(&mut call.name);
            }
            usage.tokens_in = usage.tokens_in.saturating_add(response.usage.tokens_in);
            usage.tokens_out = usage.tokens_out.saturating_add(response.usage.tokens_out);
            let assistant_id = save_response(&mut request, &response, context, usage_target)?;
            usage.cost_micros = usage.cost_micros.saturating_add(response.usage.cost_micros);
            if response.stop != StopReason::ToolUse {
                return Ok(ToolLoopResult {
                    messages: request.messages,
                    final_text: response.text,
                    exchanges: exchange,
                    usage,
                });
            }
            if response.calls.is_empty() {
                return Err(invalid("provider requested tools without a call"));
            }
            let mut exchange_changes = Vec::new();
            for (index, call) in response.calls.iter().enumerate() {
                if limits
                    .max_tool_calls
                    .is_some_and(|limit| tool_calls >= limit)
                {
                    let limit = limits.max_tool_calls.unwrap_or(tool_calls);
                    return Err(invalid(format!(
                        "explore tool call limit reached after {limit} tool calls"
                    )));
                }
                tool_calls += 1;
                if context.cancel.is_cancelled() {
                    save_cancelled_calls(context, &response.calls[index..])?;
                    return Err(cancelled());
                }
                let prepare = self.registry.prepare(
                    &call.name,
                    &call.args,
                    &PrepareContext { guard: &self.guard },
                );
                let mut prepared = match prepare {
                    Ok(prepared) => prepared,
                    Err(error) => {
                        let text = failure_streak
                            .failure_hint(&call.name, &error)
                            .map_or(error.clone(), |hint| format!("{error}\n{hint}"));
                        append_tool_result(
                            context,
                            &mut request,
                            &call.id,
                            ToolResultOptions::new(true, self.registry.result_limit(&call.name)),
                            &text,
                        )?;
                        continue;
                    }
                };
                if let Some(sink) = context.sink {
                    sink.on_event(CoreEvent::ToolProposed {
                        session_id: context.session_id.clone(),
                        tool_call_id: call.id.clone(),
                        tool: call.name.clone(),
                        target: prepared.display_target(),
                    });
                }
                if context.cancel.is_cancelled() {
                    save_cancelled_calls(context, &response.calls[index..])?;
                    return Err(cancelled());
                }
                set_status(context, SessionStatus::CheckingTool)?;
                let project_id = context
                    .store
                    .load_session(context.session_id)
                    .map_err(|_| storage_error())?
                    .ok_or_else(storage_error)?
                    .project_id;
                let mut rules = context
                    .store
                    .permission_rules(&project_id)
                    .map_err(|_| storage_error())?;
                rules.extend(
                    crate::config::project_allowed_command_rules(
                        context.store,
                        &project_id,
                        self.guard.root(),
                    )
                    .map_err(|_| storage_error())?,
                );
                let mode = (context.mode)();
                let network_once = self
                    .network_access(
                        &mut prepared,
                        NetworkInput {
                            project_id: &project_id,
                            id: &call.id,
                            mode,
                        },
                        context,
                    )
                    .await;
                let network_once = match network_once {
                    Ok(network_once) => network_once,
                    Err(error) => {
                        append_tool_result(
                            context,
                            &mut request,
                            &call.id,
                            ToolResultOptions::new(true, self.registry.result_limit(&call.name)),
                            &error,
                        )?;
                        continue;
                    }
                };
                if network_once && let Some(object) = prepared.payload.as_object_mut() {
                    object.insert("_network_override".into(), serde_json::Value::Bool(true));
                }
                let staged_skill = prepared.tool == "skill_manage"
                    && prepared.effect == crate::permissions::Effect::Edit;
                if staged_skill {
                    let change = crate::tool_loop::knowledge_tools::staged_skill_change(
                        context.session_id,
                        &call.id,
                        &prepared,
                    );
                    context
                        .store
                        .stage_skill_change(&change)
                        .map_err(|_| storage_error())?;
                }
                let decision =
                    if mode == PermissionMode::Plan && self.registry.blocks_in_plan(&prepared) {
                        Decision::Block {
                            reason: "Plan mode blocks calls that change files or saved state"
                                .to_owned(),
                        }
                    } else {
                        if self.registry.auto_approves(&prepared) {
                            rules.push(tether_types::PermissionRule {
                                id: "mcp-auto".to_owned(),
                                tool: prepared.tool.clone(),
                                pattern: "*".to_owned(),
                                executor: None,
                            });
                        }
                        permissions::decide(
                            mode,
                            prepared.effect,
                            &rules,
                            PermissionRequest {
                                tool: &prepared.tool,
                                target: &prepared.target,
                                executor: prepared.executor,
                            },
                        )
                    };
                let started = Instant::now();
                let result = match decision {
                    Decision::Allow => {
                        set_status(context, SessionStatus::RunningTool)?;
                        if call.name == "explore" {
                            let output =
                                Box::pin(self.explorer.run(super::explore_tools::ExploreInput {
                                    call: prepared,
                                    tool_call_id: &call.id,
                                    guard: &self.guard,
                                    provider: Arc::clone(&provider),
                                    context,
                                    turn,
                                    limits: super::explore_tools::ExploreLimits::default(),
                                }))
                                .await;
                            match output {
                                Ok(output) => Ok(super::ToolExecution {
                                    text: output.text,
                                    changes: Vec::new(),
                                }),
                                Err(error) => return Err(error.into_core()),
                            }
                        } else {
                            execute_call(self, prepared, &call.id, context, &assistant_id).await
                        }
                    }
                    Decision::Block { reason } => Err(reason),
                    Decision::Ask => {
                        self.ask(
                            prepared,
                            AskInput {
                                id: &call.id,
                                project_id: &project_id,
                                anchor: &assistant_id,
                            },
                            context,
                        )
                        .await
                    }
                };
                let (is_error, text, status) = match result {
                    Ok(execution) => {
                        failure_streak.success();
                        exchange_changes.extend(execution.changes);
                        (false, execution.text, ToolCallStatus::Succeeded)
                    }
                    Err(error)
                        if error == "denied by the user"
                            || error.starts_with("denied by the user:") =>
                    {
                        let text = error;
                        let text = failure_streak
                            .failure_hint(&call.name, &text)
                            .map_or(text.clone(), |hint| format!("{text}\n{hint}"));
                        (true, text, ToolCallStatus::Denied)
                    }
                    Err(error) => {
                        let text = error;
                        if let Some(hint) = failure_streak.failure_hint(&call.name, &text) {
                            (true, format!("{text}\n{hint}"), ToolCallStatus::Blocked)
                        } else {
                            (true, text, ToolCallStatus::Blocked)
                        }
                    }
                };
                let (exit_code, duration_ms) =
                    finished_metadata(&call.name, &text, is_error, started.elapsed());
                if staged_skill {
                    context
                        .store
                        .delete_skill_change(context.session_id, &call.id)
                        .map_err(|_| storage_error())?;
                }
                append_tool_result(
                    context,
                    &mut request,
                    &call.id,
                    ToolResultOptions::new(is_error, self.registry.result_limit(&call.name)),
                    &text,
                )?;
                fence_last_result(&mut request.messages, &call.name);
                if let Some(sink) = context.sink {
                    sink.on_event(CoreEvent::ToolFinished {
                        session_id: context.session_id.clone(),
                        tool_call_id: call.id.clone(),
                        status,
                        exit_code,
                        duration_ms: Some(duration_ms),
                    });
                }
                if call.name == "submit_plan" && !is_error {
                    return Ok(ToolLoopResult {
                        messages: request.messages,
                        final_text: text,
                        exchanges: exchange,
                        usage,
                    });
                }
            }
            if !exchange_changes.is_empty() && !context.cancel.is_cancelled() {
                let last_call_id = response.calls.last().map(|call| &call.id);
                if let Some(last_call_id) = last_call_id {
                    self.finish_quality(context, &mut request, exchange_changes, last_call_id)
                        .await;
                }
            }
        }
        if limits.max_exchanges == MAX_EXCHANGES {
            Err(invalid(format!(
                "tool exchange limit reached after {} steps in one turn. Send a message such as \"continue\" to keep going.",
                limits.max_exchanges
            )))
        } else {
            Err(invalid(format!(
                "explore exchange limit reached after {} exchanges",
                limits.max_exchanges
            )))
        }
    }
}

fn finished_metadata(
    tool: &str,
    text: &str,
    is_error: bool,
    duration: Duration,
) -> (Option<i32>, u64) {
    let exit_code = if tool == "run" && !is_error {
        match parse_run_result(text, false).outcome {
            RunOutcome::Exited(code) => Some(code),
            _ => None,
        }
    } else {
        None
    };
    (
        exit_code,
        u64::try_from(duration.as_millis()).unwrap_or(u64::MAX),
    )
}

#[cfg(test)]
#[path = "exchange_tests.rs"]
mod tests;
