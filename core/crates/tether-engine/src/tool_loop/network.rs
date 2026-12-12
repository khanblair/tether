//! Network access approval for tool calls that need the network.

use tether_types::{ApprovalKind, CoreEvent, PermissionMode, SessionStatus};

use super::{NetworkInput, PreparedCall, ToolLoop, ToolLoopContext, now_ms, set_status};
use crate::{ApprovalAnswer, ApprovalRequest};

fn network_blocked_hint() -> String {
    "project network access is off; turn it on in Settings, Executors".to_owned()
}

/// Saves the approval state and tells the UI that a network approval is needed.
fn announce_network_approval(
    context: &mut ToolLoopContext<'_>,
    id: &tether_types::ToolCallId,
    call: &PreparedCall,
    target: &str,
) -> Result<(), String> {
    set_status(context, SessionStatus::AwaitingApproval)
        .map_err(|_| "could not save approval state".to_owned())?;
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::ApprovalRequired {
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
            kind: ApprovalKind::NetworkAccess,
            tool: call.tool.clone(),
            target: target.to_owned(),
        });
    }
    Ok(())
}

/// Applies an allow answer. `always` saves the project network setting first.
fn allow_network(
    context: &mut ToolLoopContext<'_>,
    project_id: &tether_types::ProjectId,
    always: bool,
) -> Result<bool, String> {
    if always {
        context
            .store
            .set_project_network(project_id, true, now_ms())
            .map_err(|_| "could not save the project network setting".to_owned())?;
        set_status(context, SessionStatus::RunningTool)
            .map_err(|_| "could not save approval state".to_owned())?;
        return Ok(false);
    }
    set_status(context, SessionStatus::RunningTool)
        .map_err(|_| "could not save approval state".to_owned())?;
    Ok(true)
}

impl ToolLoop {
    pub(super) async fn network_access(
        &self,
        call: &mut PreparedCall,
        input: NetworkInput<'_>,
        context: &mut ToolLoopContext<'_>,
    ) -> Result<bool, String> {
        let required = call
            .payload
            .get("_network_required")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let linux_or_skill_install =
            call.executor == Some(tether_types::Executor::Linux) || call.tool == "skill_install";
        if !required || !linux_or_skill_install {
            return Ok(false);
        }
        if input.mode == PermissionMode::Plan {
            return Ok(false);
        }
        if input.mode == PermissionMode::Bypass {
            return Ok(true);
        }
        let state = context
            .store
            .project_network_state(input.project_id)
            .map_err(|_| "could not read the project network setting".to_owned())?;
        match state {
            Some(true) => Ok(false),
            Some(false) => Err(network_blocked_hint()),
            None => {
                self.ask_network(call, input.project_id, input.id, context)
                    .await
            }
        }
    }

    async fn ask_network(
        &self,
        call: &PreparedCall,
        project_id: &tether_types::ProjectId,
        id: &tether_types::ToolCallId,
        context: &mut ToolLoopContext<'_>,
    ) -> Result<bool, String> {
        let project_name = context
            .store
            .load_project(project_id)
            .map_err(|_| "could not read the project network setting".to_owned())?
            .map_or_else(|| project_id.as_str().to_owned(), |project| project.name);
        let command = call
            .payload
            .get("command")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&call.target);
        let action = if call.tool == "skill_install" {
            "This skill install needs the network. Allow network access for this project?"
        } else {
            "This command needs the network. Allow network access for this project?"
        };
        let target = format!("{command}\n{project_name}\n{action}");
        if context.approver.interactive() {
            announce_network_approval(context, id, call, &target)?;
        }
        let request = ApprovalRequest {
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
            kind: ApprovalKind::NetworkAccess,
            tool: call.tool.clone(),
            target,
        };
        let answer = context
            .approver
            .decide(request, context.cancel.clone())
            .await;
        match answer {
            ApprovalAnswer::Allow { always } | ApprovalAnswer::AllowFromNotification { always } => {
                allow_network(context, project_id, always)
            }
            ApprovalAnswer::Deny { .. } | ApprovalAnswer::DenyFromNotification { .. } => {
                context
                    .store
                    .set_project_network(project_id, false, now_ms())
                    .map_err(|_| "could not save the project network setting".to_owned())?;
                set_status(context, SessionStatus::Requesting)
                    .map_err(|_| "could not save approval state".to_owned())?;
                Err(network_blocked_hint())
            }
        }
    }
}
