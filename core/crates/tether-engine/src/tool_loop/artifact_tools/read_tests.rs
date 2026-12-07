//! Tests for paging `artifact_read` and the larger result limit it gets.

use std::sync::Arc;

use serde_json::{Value, json};
use tether_store::{BlobStore, Store};
use tether_types::{MessagePart, PermissionMode, SessionId, ToolCallId};
use tokio_util::sync::CancellationToken;

use tether_workspace::PathGuard;

use super::tests::{context, prepare, run_call, tools};
use crate::ToolHandler;

#[test]
fn artifact_read_reassembles_a_large_body_in_slices() {
    let tools = tools();
    let (_directory, guard) = context();
    let body = "0123456789abcdef".repeat(12_800);
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Large","format":"document","content":body}),
    )
    .expect("create");
    let id = serde_json::from_str::<Value>(&created.text).expect("create JSON")["artifact_id"]
        .as_str()
        .expect("id")
        .to_owned();
    let mut offset = 0;
    let mut assembled = String::new();
    loop {
        let read = run_call(
            &tools,
            &guard,
            "artifact_read",
            &json!({"id":id,"offset":offset}),
        )
        .expect("read");
        let value: Value = serde_json::from_str(&read.text).expect("read JSON");
        assert_eq!(value["offset"], offset);
        assembled.push_str(value["content"].as_str().expect("content"));
        let Some(next) = value["next_offset"].as_u64() else {
            break;
        };
        offset = next;
    }
    assert_eq!(assembled, body);
}

#[test]
fn artifact_read_uses_boundaries_and_clamps_the_limit() {
    let tools = tools();
    let (_directory, guard) = context();
    let body = "あ".repeat(30_000);
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Unicode","format":"document","content":body}),
    )
    .expect("create");
    let id = serde_json::from_str::<Value>(&created.text).expect("create JSON")["artifact_id"]
        .as_str()
        .expect("id")
        .to_owned();
    for offset in [1, 2] {
        let read = run_call(
            &tools,
            &guard,
            "artifact_read",
            &json!({"id":id,"offset":offset,"limit":3}),
        )
        .expect("read");
        let value: Value = serde_json::from_str(&read.text).expect("read JSON");
        assert_eq!(value["offset"], 3);
        assert_eq!(value["content"], "あ");
    }
    let default =
        run_call(&tools, &guard, "artifact_read", &json!({"id":id})).expect("default read");
    let default: Value = serde_json::from_str(&default.text).expect("default JSON");
    assert_eq!(default["content"].as_str().expect("content").len(), 65_535);
    let clamped = run_call(
        &tools,
        &guard,
        "artifact_read",
        &json!({"id":id,"limit":100_000}),
    )
    .expect("clamped read");
    let clamped: Value = serde_json::from_str(&clamped.text).expect("clamped JSON");
    assert_eq!(clamped["content"].as_str().expect("content").len(), 65_535);
}

/// More pages than the narrow test body can need, so a stuck offset fails instead of hanging.
const MAX_PAGES: usize = 32;

/// Reads a whole artifact in pages of `limit` bytes, checking that each page moves forward.
fn read_in_pages(tools: &super::ArtifactTools, guard: &PathGuard, id: &str, limit: u64) -> String {
    let mut assembled = String::new();
    let mut offset = 0_u64;
    for _ in 0..=MAX_PAGES {
        let read = run_call(
            tools,
            guard,
            "artifact_read",
            &json!({"id":id,"offset":offset,"limit":limit}),
        )
        .expect("read");
        let value: Value = serde_json::from_str(&read.text).expect("read JSON");
        let content = value["content"].as_str().expect("content");
        assert!(!content.is_empty(), "empty page at {offset}, limit {limit}");
        assembled.push_str(content);
        let Some(next) = value["next_offset"].as_u64() else {
            break;
        };
        assert!(next > offset, "offset stuck at {offset}, limit {limit}");
        offset = next;
    }
    assembled
}

#[test]
fn artifact_read_always_advances_when_the_limit_is_smaller_than_a_character() {
    let tools = tools();
    let (_directory, guard) = context();
    let body = "aあé😀z";
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Narrow","format":"document","content":body}),
    )
    .expect("create");
    let id = serde_json::from_str::<Value>(&created.text).expect("create JSON")["artifact_id"]
        .as_str()
        .expect("id")
        .to_owned();
    for limit in 1..=4 {
        assert_eq!(
            read_in_pages(&tools, &guard, &id, limit),
            body,
            "limit {limit}"
        );
    }
}

#[test]
fn artifact_read_treats_null_paging_arguments_as_absent() {
    let tools = tools();
    let (_directory, guard) = context();
    let created = run_call(
        &tools,
        &guard,
        "artifact_create",
        &json!({"title":"Null paging","format":"document","content":"hello"}),
    )
    .expect("create");
    let id = serde_json::from_str::<Value>(&created.text).expect("create JSON")["artifact_id"]
        .as_str()
        .expect("id")
        .to_owned();
    let read = run_call(
        &tools,
        &guard,
        "artifact_read",
        &json!({"id":id,"offset":null,"limit":null}),
    )
    .expect("read with null paging");
    let value: Value = serde_json::from_str(&read.text).expect("read JSON");
    assert_eq!(value["offset"], 0);
    assert_eq!(value["content"], "hello");
}

#[test]
fn artifact_read_rejects_bad_paging_arguments() {
    let tools = tools();
    let (_directory, guard) = context();
    for (arguments, message) in [
        (
            json!({"id":"a","offset":-1}),
            "offset must be a non-negative integer",
        ),
        (
            json!({"id":"a","offset":1.5}),
            "offset must be a non-negative integer",
        ),
        (
            json!({"id":"a","limit":0}),
            "limit must be an integer from 1 to 65536",
        ),
        (
            json!({"id":"a","limit":1.5}),
            "limit must be an integer from 1 to 65536",
        ),
        (json!({"id":"a","other":1}), "unknown tool argument"),
    ] {
        assert_eq!(
            prepare(&tools, &guard, "artifact_read", &arguments).expect_err("invalid paging"),
            message
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the result clip fixture checks both handler paths"
)]
fn artifact_read_result_reaches_the_model_without_the_normal_clip() {
    let root = tempfile::tempdir().expect("tempdir");
    let database = root.path().join("tether.db");
    drop(Store::open(&database).expect("store"));
    rusqlite::Connection::open(&database)
        .expect("connection")
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .expect("seed");
    let mut store = Store::open(&database).expect("store");
    let blobs = BlobStore::open(root.path().join("blobs")).expect("blobs");
    let session = SessionId::new("s");
    let approver = |_: &str, _: &str| true;
    let mode = || PermissionMode::Ask;
    let mut context = crate::tool_loop::ToolLoopContext {
        session_id: &session,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approver,
        mode: &mode,
        sink: None,
    };
    let body = "x".repeat(60 * 1024);
    let mut request = tether_providers::ChatRequest {
        model_id: "m".into(),
        system: String::new(),
        messages: Vec::new(),
        tools: Vec::new(),
        max_output_tokens: 1,
        reasoning: None,
    };
    let tools = tools();
    crate::tool_loop::offload::append_tool_result(
        &mut context,
        &mut request,
        &ToolCallId::new("artifact-call"),
        crate::tool_loop::offload::ToolResultOptions {
            is_error: false,
            result_limit: tools.result_limit("artifact_read"),
        },
        &body,
    )
    .expect("artifact result");
    crate::tool_loop::offload::append_tool_result(
        &mut context,
        &mut request,
        &ToolCallId::new("other-call"),
        crate::tool_loop::offload::ToolResultOptions {
            is_error: false,
            result_limit: None,
        },
        &body,
    )
    .expect("other result");
    let MessagePart::ToolResult {
        text: artifact_text,
        result_ref: artifact_ref,
        ..
    } = &request.messages[0].parts[0]
    else {
        panic!("missing artifact result");
    };
    assert_eq!(artifact_text, &body);
    assert!(artifact_ref.is_none());
    let MessagePart::ToolResult {
        text: other_text,
        result_ref: Some(_),
        ..
    } = &request.messages[1].parts[0]
    else {
        panic!("other result was not clipped");
    };
    assert!(other_text.len() < body.len());
}

#[test]
fn the_registry_gives_only_artifact_read_the_larger_result_limit() {
    let registry =
        crate::tool_loop::registry::ToolRegistry::new(vec![Arc::new(tools())]).expect("registry");
    assert_eq!(registry.result_limit("artifact_read"), Some(262_144));
    assert_eq!(registry.result_limit("artifact_create"), None);
    assert_eq!(registry.result_limit("no_such_tool"), None);
}
