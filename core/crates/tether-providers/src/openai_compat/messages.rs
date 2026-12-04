//! Maps Tether messages to Chat Completions messages.

use serde_json::{Value, json};
use tether_types::{Message, MessagePart, Role};

use crate::ProviderError;
use crate::{ChatRequestOptions, image};

const SUMMARY_HEADER: &str = "[Summary of the earlier conversation]\n";

pub(super) fn to_messages(
    request: &crate::ChatRequest,
    dialect: super::Dialect,
    options: &ChatRequestOptions,
) -> Result<Vec<Value>, ProviderError> {
    let mut messages = Vec::new();
    if !request.system.is_empty() {
        messages.push(json!({"role": "system", "content": request.system}));
    }
    for message in request.messages.iter().filter(|message| !message.rewound) {
        if message.role == Role::SystemNote {
            continue;
        }
        messages.extend(message_values(
            message,
            dialect,
            !request.tools.is_empty(),
            options,
            &request.model_id,
        )?);
    }
    Ok(messages)
}

fn message_values(
    message: &Message,
    dialect: super::Dialect,
    request_has_tools: bool,
    options: &ChatRequestOptions,
    model: &str,
) -> Result<Vec<Value>, ProviderError> {
    let mut parts = collect_parts(&message.parts, message.role, options, model)?;
    // Every tool result is its own `tool` message, ahead of any text the message also holds.
    let mut values = std::mem::take(&mut parts.tool_results);
    values.extend(text_and_calls_message(
        message.role,
        parts,
        dialect,
        request_has_tools,
    ));
    Ok(values)
}

fn text_and_calls_message(
    role: Role,
    parts: Parts,
    dialect: super::Dialect,
    request_has_tools: bool,
) -> Option<Value> {
    let role = if parts.has_summary {
        "user"
    } else {
        match role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool | Role::SystemNote => return None,
        }
    };
    if parts.text.is_empty() && parts.images.is_empty() && parts.tool_calls.is_empty() {
        return None;
    }
    let content = content_value(&parts);
    let mut value = json!({"role": role, "content": content});
    if !parts.tool_calls.is_empty() {
        value["tool_calls"] = Value::Array(parts.tool_calls);
    }
    if role == "assistant"
        && dialect == super::Dialect::DeepSeek
        && request_has_tools
        && !parts.thinking.is_empty()
    {
        value["reasoning_content"] = Value::String(parts.thinking);
    }
    Some(value)
}

struct Parts {
    text: String,
    images: Vec<Value>,
    tool_calls: Vec<Value>,
    tool_results: Vec<Value>,
    has_summary: bool,
    thinking: String,
}

fn collect_parts(
    parts: &[MessagePart],
    role: Role,
    options: &ChatRequestOptions,
    model: &str,
) -> Result<Parts, ProviderError> {
    let mut values = Parts {
        text: String::new(),
        images: Vec::new(),
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        has_summary: false,
        thinking: String::new(),
    };
    for part in parts {
        collect_part(part, role, options, model, &mut values)?;
    }
    Ok(values)
}

fn collect_part(
    part: &MessagePart,
    role: Role,
    options: &ChatRequestOptions,
    model: &str,
    values: &mut Parts,
) -> Result<(), ProviderError> {
    match part {
        MessagePart::Text { text } if !text.trim().is_empty() => values.text.push_str(text),
        MessagePart::ToolCall {
            id,
            tool,
            args_json,
        } => {
            let _: Value =
                serde_json::from_str(args_json).map_err(|_| ProviderError::InvalidRequest {
                    message: format!(
                        "the arguments of tool call {id} for {tool} are not valid JSON"
                    ),
                })?;
            values.tool_calls.push(json!({"id": id.as_str(), "type": "function", "function": {"name": tool, "arguments": args_json}}));
        }
        MessagePart::ToolResult {
            tool_call_id, text, ..
        } => {
            values.tool_results.push(
                json!({"role": "tool", "tool_call_id": tool_call_id.as_str(), "content": text}),
            );
        }
        MessagePart::CompactionSummary { text } => {
            values.has_summary = true;
            values.text.push_str(SUMMARY_HEADER);
            values.text.push_str(text);
        }
        MessagePart::ImageRef {
            blob_hash,
            media_type,
        } if role == Role::User => {
            let data = image::image(blob_hash, media_type, options, image::OPENAI_LIMIT, model)?;
            values.images.push(json!({
                "type": "image_url",
                "image_url": {"url": format!(
                    "data:{};base64,{}",
                    media_type,
                    image::base64(&data.bytes)
                )}
            }));
        }
        MessagePart::ImageRef { .. } | MessagePart::Text { .. } | MessagePart::Citations { .. } => {
        }
        MessagePart::Thinking { text } => values.thinking.push_str(text),
    }
    Ok(())
}

fn content_value(parts: &Parts) -> Value {
    if parts.images.is_empty() {
        return if parts.text.is_empty() {
            Value::Null
        } else {
            Value::String(parts.text.clone())
        };
    }
    let mut content = Vec::with_capacity(parts.images.len() + usize::from(!parts.text.is_empty()));
    if !parts.text.is_empty() {
        content.push(json!({"type": "text", "text": parts.text}));
    }
    content.extend(parts.images.iter().cloned());
    Value::Array(content)
}
