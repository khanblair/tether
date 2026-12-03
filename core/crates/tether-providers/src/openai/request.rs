//! Builds OpenAI Responses API request bodies.

use serde_json::{Map, Value, json};

use super::messages::to_api_input;
use crate::{ChatRequest, ChatRequestOptions, ProviderError, ReasoningEffort, ToolSpec};

/// Builds a request that asks for reasoning summaries, as the default configuration does.
#[cfg(test)]
pub(super) fn build_body(request: &ChatRequest) -> Result<Value, ProviderError> {
    build_body_with_options(request, &ChatRequestOptions::default(), true, false)
}

/// Builds a streaming Responses API request. With `reasoning_summary` set, a reasoning effort
/// also asks for a summary, because OpenAI sends summary deltas only on request.
#[cfg(test)]
pub(super) fn build_body_with(
    request: &ChatRequest,
    reasoning_summary: bool,
) -> Result<Value, ProviderError> {
    build_body_with_options(
        request,
        &ChatRequestOptions::default(),
        reasoning_summary,
        false,
    )
}

pub(super) fn build_body_with_options(
    request: &ChatRequest,
    options: &ChatRequestOptions,
    reasoning_summary: bool,
    supports_native_web_search: bool,
) -> Result<Value, ProviderError> {
    let mut body = Map::new();
    body.insert("model".to_owned(), json!(request.model_id));
    body.insert("stream".to_owned(), Value::Bool(true));
    body.insert("store".to_owned(), Value::Bool(false));
    body.insert(
        "max_output_tokens".to_owned(),
        json!(request.max_output_tokens),
    );
    if !request.system.is_empty() {
        body.insert("instructions".to_owned(), json!(request.system));
    }
    body.insert(
        "input".to_owned(),
        Value::Array(to_api_input(&request.messages, options, &request.model_id)?),
    );
    let tools = tools_json(
        &request.tools,
        options,
        supports_native_web_search,
        &request.model_id,
    )?;
    if tools.as_array().is_some_and(|tools| !tools.is_empty()) {
        body.insert("tools".to_owned(), tools);
    }
    if let Some(effort) = request.reasoning {
        let mut reasoning = json!({ "effort": effort_name(effort) });
        if reasoning_summary {
            reasoning["summary"] = json!("auto");
        }
        body.insert("reasoning".to_owned(), reasoning);
    }
    Ok(Value::Object(body))
}

fn effort_name(effort: ReasoningEffort) -> &'static str {
    match effort {
        ReasoningEffort::Low => "low",
        ReasoningEffort::Medium => "medium",
        ReasoningEffort::High => "high",
    }
}

fn tools_json(
    tools: &[ToolSpec],
    options: &ChatRequestOptions,
    supports_native_web_search: bool,
    model: &str,
) -> Result<Value, ProviderError> {
    tools
        .iter()
        .map(tool_json)
        .collect::<Result<Vec<_>, _>>()
        .and_then(|mut tools| {
            if let Some(search) = web_search_tool(options, supports_native_web_search, model)? {
                tools.push(search);
            }
            Ok(Value::Array(tools))
        })
}

fn web_search_tool(
    options: &ChatRequestOptions,
    supported: bool,
    model: &str,
) -> Result<Option<Value>, ProviderError> {
    if !options.native_web_search {
        return Ok(None);
    }
    if !supported {
        return Err(ProviderError::NotSupported {
            model: model.to_owned(),
            feature: "native web search".to_owned(),
        });
    }
    Ok(Some(json!({"type": "web_search"})))
}

fn tool_json(tool: &ToolSpec) -> Result<Value, ProviderError> {
    let parameters: Value = serde_json::from_str(&tool.input_schema_json).map_err(|_| {
        ProviderError::InvalidRequest {
            message: format!("the input schema of tool {} is not valid JSON", tool.name),
        }
    })?;
    Ok(json!({
        "type": "function",
        "name": tool.name,
        "description": tool.description,
        "parameters": parameters,
    }))
}
