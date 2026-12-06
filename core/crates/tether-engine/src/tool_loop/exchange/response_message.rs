use tether_providers::ChatRequest;
use tether_types::{CoreError, CoreEvent, MessageId, MessagePart, Role};

use super::super::stream::Response;
use super::super::{ToolLoopContext, UsageTarget, now_ms, storage_error};

pub(super) fn save_response(
    request: &mut ChatRequest,
    response: &Response,
    context: &mut ToolLoopContext<'_>,
    usage_target: &mut Option<UsageTarget<'_>>,
) -> Result<MessageId, CoreError> {
    let parts = response_parts(response);
    let assistant = if let Some(id) = &response.message_id {
        context
            .store
            .replace_message_parts(id, &parts)
            .map_err(|_| storage_error())?;
        context
            .store
            .messages(context.session_id)
            .map_err(|_| storage_error())?
            .into_iter()
            .find(|message| message.id == *id)
            .ok_or_else(storage_error)?
    } else {
        context
            .store
            .append_message(context.session_id, Role::Assistant, &parts, now_ms())
            .map_err(|_| storage_error())?
    };
    emit_citations(context, &assistant.id, response);
    let assistant_id = assistant.id.clone();
    request.messages.push(assistant);
    record_usage(request, response, context, usage_target)?;
    Ok(assistant_id)
}

fn response_parts(response: &Response) -> Vec<MessagePart> {
    let mut parts = Vec::new();
    if !response.thinking.is_empty() {
        parts.push(MessagePart::Thinking {
            text: response.thinking.clone(),
        });
    }
    if !response.text.is_empty() {
        parts.push(MessagePart::Text {
            text: response.text.clone(),
        });
    }
    parts.extend(response.calls.iter().map(|call| MessagePart::ToolCall {
        id: call.id.clone(),
        tool: call.name.clone(),
        args_json: call.args.clone(),
    }));
    if !response.citations.is_empty() {
        parts.push(MessagePart::Citations {
            sources: response
                .citations
                .iter()
                .map(|citation| tether_types::Citation {
                    title: citation.title.clone(),
                    url: citation.url.clone(),
                })
                .collect(),
        });
    }
    parts
}

fn emit_citations(
    context: &ToolLoopContext<'_>,
    message_id: &tether_types::MessageId,
    response: &Response,
) {
    if response.citations.is_empty() {
        return;
    }
    if let Some(sink) = context.sink {
        sink.on_event(CoreEvent::Citations {
            session_id: context.session_id.clone(),
            message_id: message_id.clone(),
            citations: response
                .citations
                .iter()
                .map(|citation| tether_types::Citation {
                    title: citation.title.clone(),
                    url: citation.url.clone(),
                })
                .collect(),
        });
    }
}

fn record_usage(
    request: &ChatRequest,
    response: &Response,
    context: &mut ToolLoopContext<'_>,
    usage_target: &mut Option<UsageTarget<'_>>,
) -> Result<(), CoreError> {
    let now = now_ms();
    if let Some(target) = usage_target.as_mut() {
        target
            .store
            .record_response_usage(&tether_store::ResponseUsageRecord {
                session_id: target.session.id.clone(),
                provider: target.session.provider,
                model_id: request.model_id.clone(),
                project_id: target.session.project_id.as_str().into(),
                day: crate::usage::utc_day_from_ms(now),
                usage: response.usage,
                price_known: response.price_known,
                now_ms: now,
            })
            .map_err(|_| storage_error())?;
    } else {
        let session = context
            .store
            .load_session(context.session_id)
            .map_err(|_| storage_error())?
            .ok_or_else(storage_error)?;
        context
            .store
            .record_response_usage(&tether_store::ResponseUsageRecord {
                session_id: context.session_id.clone(),
                provider: session.provider,
                model_id: request.model_id.clone(),
                project_id: session.project_id.as_str().into(),
                day: crate::usage::utc_day_from_ms(now),
                usage: response.usage,
                price_known: response.price_known,
                now_ms: now,
            })
            .map_err(|_| storage_error())?;
    }
    Ok(())
}
