//! Builds Gemini generate-content request bodies.

use serde_json::{Map, Value, json};

use super::messages::to_contents;
use crate::{ChatRequest, ChatRequestOptions, ProviderError, ReasoningEffort, ToolSpec};

/// Builds a streaming Gemini request.
#[cfg(test)]
pub(super) fn build_body(request: &ChatRequest) -> Result<Value, ProviderError> {
    build_body_with(request, &ChatRequestOptions::default(), false)
}

pub(super) fn build_body_with(
    request: &ChatRequest,
    options: &ChatRequestOptions,
    supports_native_web_search: bool,
) -> Result<Value, ProviderError> {
    let mut body = Map::new();
    if !request.system.is_empty() {
        body.insert(
            "systemInstruction".to_owned(),
            json!({"parts":[{"text":request.system}]}),
        );
    }
    body.insert(
        "contents".to_owned(),
        Value::Array(to_contents(&request.messages, options, &request.model_id)?),
    );
    body.insert(
        "generationConfig".to_owned(),
        generation_config(request.max_output_tokens, request.reasoning),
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
    Ok(Value::Object(body))
}

fn generation_config(max_output_tokens: u32, reasoning: Option<ReasoningEffort>) -> Value {
    let mut config = Map::new();
    config.insert("maxOutputTokens".to_owned(), json!(max_output_tokens));
    if let Some(effort) = reasoning {
        config.insert(
            "thinkingConfig".to_owned(),
            json!({"includeThoughts":true,"thinkingBudget":thinking_budget(effort)}),
        );
    }
    Value::Object(config)
}

fn thinking_budget(effort: ReasoningEffort) -> u32 {
    match effort {
        ReasoningEffort::Low => 1024,
        ReasoningEffort::Medium => 8192,
        ReasoningEffort::High => 24576,
    }
}

fn tools_json(
    tools: &[ToolSpec],
    options: &ChatRequestOptions,
    supports_native_web_search: bool,
    model: &str,
) -> Result<Value, ProviderError> {
    let declarations = tools
        .iter()
        .map(|tool| {
            let parameters: Value =
                serde_json::from_str(&tool.input_schema_json).map_err(|_| {
                    ProviderError::InvalidRequest {
                        message: format!(
                            "the input schema of tool {} is not valid JSON",
                            tool.name
                        ),
                    }
                })?;
            Ok(json!({
                "name": tool.name,
                "description": tool.description,
                "parametersJsonSchema": parameters,
            }))
        })
        .collect::<Result<Vec<_>, ProviderError>>()?;
    let mut groups = Vec::new();
    if !declarations.is_empty() {
        groups.push(json!({"functionDeclarations": declarations}));
    }
    if options.native_web_search {
        if !supports_native_web_search {
            return Err(ProviderError::NotSupported {
                model: model.to_owned(),
                feature: "native web search".to_owned(),
            });
        }
        groups.push(json!({"google_search": {}}));
    }
    Ok(Value::Array(groups))
}
