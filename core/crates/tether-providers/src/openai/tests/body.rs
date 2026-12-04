//! Request body mapping tests.

use serde_json::{Value, json};
use tether_types::{MessagePart, Role, ToolCallId};

use super::{message, request, text};
use crate::openai::request::{build_body, build_body_with, build_body_with_options};
use crate::{ChatRequestOptions, ImageData, ProviderError, ReasoningEffort, ToolSpec};
use tether_types::Support;

fn tool() -> ToolSpec {
    ToolSpec {
        name: "read_file".to_owned(),
        description: "Reads a file.".to_owned(),
        input_schema_json: r#"{"type":"object","properties":{"path":{"type":"string"}}}"#
            .to_owned(),
    }
}

fn body(request: &crate::ChatRequest) -> Value {
    build_body(request).unwrap()
}

fn image_options() -> ChatRequestOptions {
    let mut options = ChatRequestOptions {
        supports_images: Support::Yes,
        ..ChatRequestOptions::default()
    };
    options.image_data.insert(
        "x".to_owned(),
        ImageData {
            mime_type: "image/jpeg".to_owned(),
            bytes: vec![0, 1, 2],
        },
    );
    options
}

#[test]
fn text_request_has_responses_fields() {
    assert_eq!(
        body(&request()),
        json!({
            "model":"gpt-test", "stream":true, "store":false, "max_output_tokens":64,
            "input":[{"role":"user","content":[{"type":"input_text","text":"Hello"}]}]
        })
    );
}

#[test]
fn instructions_and_tools_are_mapped() {
    let mut chat = request();
    chat.system = "Be brief.".to_owned();
    chat.tools = vec![tool()];
    assert_eq!(body(&chat)["instructions"], "Be brief.");
    assert_eq!(
        body(&chat)["tools"][0],
        json!({
        "type":"function", "name":"read_file", "description":"Reads a file.",
            "parameters":{"type":"object","properties":{"path":{"type":"string"}}}
        })
    );
}

#[test]
fn history_is_flat_and_keeps_tool_items_in_order() {
    let mut chat = request();
    chat.messages = vec![
        message(
            Role::Assistant,
            vec![
                text("Reading."),
                MessagePart::ToolCall {
                    id: ToolCallId::new("call_1"),
                    tool: "read_file".to_owned(),
                    args_json: r#"{"path":"a.rs"}"#.to_owned(),
                },
            ],
        ),
        message(
            Role::Tool,
            vec![MessagePart::ToolResult {
                tool_call_id: ToolCallId::new("call_1"),
                is_error: true,
                text: "failed".to_owned(),
                result_ref: None,
            }],
        ),
        message(Role::User, vec![text("Try again.")]),
    ];
    assert_eq!(
        body(&chat)["input"],
        json!([
            {"role":"assistant","content":[{"type":"output_text","text":"Reading."}]},
            {"type":"function_call","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"a.rs\"}"},
            {"type":"function_call_output","call_id":"call_1","output":"failed"},
            {"role":"user","content":[{"type":"input_text","text":"Try again."}]}
        ])
    );
    assert!(body(&chat)["input"][1].get("id").is_none());
}

#[test]
fn reasoning_summary_and_rejections_work() {
    let mut chat = request();
    chat.reasoning = Some(ReasoningEffort::High);
    chat.messages = vec![message(
        Role::User,
        vec![MessagePart::CompactionSummary {
            text: "Earlier.".to_owned(),
        }],
    )];
    assert_eq!(
        body(&chat)["reasoning"],
        json!({"effort":"high","summary":"auto"})
    );
    assert_eq!(
        body(&chat)["input"][0]["content"][0]["text"],
        "[Summary of the earlier conversation]\nEarlier."
    );
}

#[test]
fn images_and_bad_json_are_rejected() {
    let mut image = request();
    image.messages = vec![message(
        Role::User,
        vec![MessagePart::ImageRef {
            blob_hash: "x".to_owned(),
            media_type: "image/png".to_owned(),
        }],
    )];
    assert!(matches!(
        build_body(&image),
        Err(ProviderError::InvalidImage { .. })
    ));
    let mut bad_tool = tool();
    bad_tool.input_schema_json = "bad".to_owned();
    let mut schema = request();
    schema.tools = vec![bad_tool];
    assert!(matches!(
        build_body(&schema),
        Err(ProviderError::InvalidRequest { .. })
    ));
}

#[test]
fn an_image_part_uses_an_openai_data_url() {
    let mut chat = request();
    chat.messages[0].parts.push(MessagePart::ImageRef {
        blob_hash: "x".to_owned(),
        media_type: "image/jpeg".to_owned(),
    });
    let body = build_body_with_options(&chat, &image_options(), true, false).unwrap();
    assert_eq!(
        body["input"][1],
        json!({"role":"user","content":[{"type":"input_image","image_url":"data:image/jpeg;base64,AAEC"}]})
    );
}

#[test]
fn images_are_rejected_when_the_catalog_says_no() {
    let mut chat = request();
    chat.messages[0].parts.push(MessagePart::ImageRef {
        blob_hash: "x".to_owned(),
        media_type: "image/jpeg".to_owned(),
    });
    let mut options = image_options();
    options.supports_images = Support::No;
    assert!(matches!(
        build_body_with_options(&chat, &options, true, false),
        Err(ProviderError::NotSupported { .. })
    ));
}

#[test]
fn native_web_search_is_declared_and_rejected_for_unsupported_models() {
    let mut chat = request();
    chat.model_id = "gpt-4.1".to_owned();
    let options = ChatRequestOptions {
        native_web_search: true,
        ..ChatRequestOptions::default()
    };
    assert_eq!(
        build_body_with_options(&chat, &options, true, true).unwrap()["tools"],
        json!([{"type":"web_search"}])
    );
    chat.model_id = "gpt-4o-mini".to_owned();
    assert!(matches!(
        build_body_with_options(&chat, &options, true, false),
        Err(ProviderError::NotSupported { .. })
    ));
}

#[test]
fn system_notes_rewound_messages_and_whitespace_are_skipped() {
    let mut chat = request();
    let mut rewound = message(Role::User, vec![text("gone")]);
    rewound.rewound = true;
    chat.messages = vec![
        rewound,
        message(Role::SystemNote, vec![text("note")]),
        message(Role::User, vec![text("  ")]),
        message(Role::User, vec![text("kept")]),
    ];
    assert_eq!(
        body(&chat)["input"],
        json!([{"role":"user","content":[{"type":"input_text","text":"kept"}]}])
    );
}

#[test]
fn tool_call_arguments_that_are_not_json_are_rejected() {
    let mut chat = request();
    chat.messages = vec![message(
        Role::Assistant,
        vec![MessagePart::ToolCall {
            id: tether_types::ToolCallId::new("call_1"),
            tool: "read_file".to_owned(),
            args_json: "{nope".to_owned(),
        }],
    )];
    assert!(matches!(
        build_body(&chat),
        Err(ProviderError::InvalidRequest { .. })
    ));
}

#[test]
fn the_reasoning_summary_can_be_turned_off() {
    let mut chat = request();
    chat.reasoning = Some(ReasoningEffort::Low);
    let value = build_body_with(&chat, false).unwrap();
    assert_eq!(value["reasoning"], json!({"effort":"low"}));
}
