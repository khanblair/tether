//! Approval prompts for tool calls and the decisions they record.

use tether_types::{ApprovalKind, CoreError, CoreEvent, SessionStatus};

use super::execution::execute_call;
use super::{
    AskInput, PreparedCall, ToolExecution, ToolLoop, ToolLoopContext, now_ms, set_status,
    storage_error,
};
use crate::permissions;
use crate::{ApprovalAnswer, ApprovalRequest};

impl ToolLoop {
    pub(super) async fn ask(
        &self,
        call: PreparedCall,
        input: AskInput<'_>,
        context: &mut ToolLoopContext<'_>,
    ) -> Result<ToolExecution, String> {
        let id = input.id;
        if context.approver.interactive() {
            set_status(context, SessionStatus::AwaitingApproval)
                .map_err(|_| "could not save approval state".to_owned())?;
            emit_approval_required(context, id, &call);
        }
        let request = ApprovalRequest {
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
            kind: ApprovalKind::Tool,
            tool: call.tool.clone(),
            target: call.display_target(),
        };
        let answer = context
            .approver
            .decide(request, context.cancel.clone())
            .await;
        let answer = if context.cancel.is_cancelled() {
            ApprovalAnswer::Deny {
                reason: Some("cancelled".into()),
            }
        } else {
            answer
        };
        record_approval(context, id, &call, &answer)
            .map_err(|_| "could not save approval".to_owned())?;
        match answer {
            ApprovalAnswer::Allow { always } | ApprovalAnswer::AllowFromNotification { always } => {
                save_always_rule(context, input.project_id, &call, always)?;
                set_status(context, SessionStatus::RunningTool)
                    .map_err(|_| "could not save approval state".to_owned())?;
                execute_call(self, call, id, context, input.anchor).await
            }
            ApprovalAnswer::Deny { reason } | ApprovalAnswer::DenyFromNotification { reason } => {
                set_status(context, SessionStatus::Requesting)
                    .map_err(|_| "could not save approval state".to_owned())?;
                Err(denial(reason))
            }
        }
    }
}

fn emit_approval_required(
    context: &ToolLoopContext<'_>,
    id: &tether_types::ToolCallId,
    call: &PreparedCall,
) {
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::ApprovalRequired {
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
            kind: ApprovalKind::Tool,
            tool: call.tool.clone(),
            target: call.display_target(),
        });
    }
}

fn save_always_rule(
    context: &mut ToolLoopContext<'_>,
    project_id: &tether_types::ProjectId,
    call: &PreparedCall,
    always: bool,
) -> Result<(), String> {
    if !always {
        return Ok(());
    }
    let Some(rule) = permissions::rule_for(call.effect, &call.tool, &call.target, call.executor)
    else {
        return Ok(());
    };
    context
        .store
        .add_permission_rule(project_id, &rule, now_ms())
        .map_err(|_| "could not save permission rule".to_owned())?;
    Ok(())
}

fn record_approval(
    context: &mut ToolLoopContext<'_>,
    id: &tether_types::ToolCallId,
    call: &PreparedCall,
    answer: &ApprovalAnswer,
) -> Result<(), CoreError> {
    let (decision, reason, via) = match answer {
        ApprovalAnswer::Allow { .. } => ("allow", None, "app"),
        ApprovalAnswer::AllowFromNotification { .. } => ("allow", None, "notification"),
        ApprovalAnswer::Deny { reason } => ("deny", reason.clone(), "app"),
        ApprovalAnswer::DenyFromNotification { reason } => ("deny", reason.clone(), "notification"),
    };
    context
        .store
        .record_approval(&tether_store::ApprovalRecord {
            id: format!("{}-{}-{}", context.session_id, id, now_ms()),
            session_id: context.session_id.clone(),
            tool_call_id: id.clone(),
            tool: call.tool.clone(),
            target: call.display_target(),
            decision: decision.into(),
            reason,
            decided_at: now_ms(),
            via: via.into(),
        })
        .map_err(|_| storage_error())
}

fn denial(reason: Option<String>) -> String {
    reason.map_or_else(
        || "denied by the user".into(),
        |reason| format!("denied by the user: {reason}"),
    )
}
