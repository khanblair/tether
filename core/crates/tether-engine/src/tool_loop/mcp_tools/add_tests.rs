use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tether_types::{SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::*;
use crate::permissions::{Decision, Effect, PermissionRequest};
use crate::tool_loop::{ExecuteContext, PrepareContext, PreparedCall, ToolHandler, ToolOutput};

#[derive(Clone)]
struct FakeAdder {
    available: bool,
    calls: Arc<Mutex<Vec<(McpAddRequest, ToolCallId)>>>,
    outcome: Arc<Mutex<Result<McpAddOutcome, String>>>,
    servers: Arc<Mutex<Vec<McpServerSummary>>>,
}

impl McpServerAdder for FakeAdder {
    fn stdio_available(&self) -> bool {
        self.available
    }

    fn list_servers(&self) -> Vec<McpServerSummary> {
        self.servers.lock().unwrap().clone()
    }

    fn add_server<'a>(
        &'a self,
        request: McpAddRequest,
        tool_call_id: &'a ToolCallId,
        _cancel: CancellationToken,
    ) -> crate::BoxFuture<'a, Result<McpAddOutcome, String>> {
        self.calls
            .lock()
            .unwrap()
            .push((request, tool_call_id.clone()));
        let outcome = self.outcome.lock().unwrap().clone();
        Box::pin(async move { outcome })
    }

    fn update_server<'a>(
        &'a self,
        _request: McpUpdateRequest,
        _tool_call_id: &'a ToolCallId,
        _cancel: CancellationToken,
    ) -> crate::BoxFuture<'a, Result<McpAddOutcome, String>> {
        let outcome = self.outcome.lock().unwrap().clone();
        Box::pin(async move { outcome })
    }

    fn saved_address(&self, name: &str) -> Option<String> {
        match name {
            "docs" => Some("https://saved.example/mcp".to_owned()),
            "local" => Some("TOKEN=<secret> node server.js".to_owned()),
            _ => None,
        }
    }
}

fn fake(available: bool) -> Arc<FakeAdder> {
    Arc::new(FakeAdder {
        available,
        calls: Arc::new(Mutex::new(Vec::new())),
        outcome: Arc::new(Mutex::new(Ok(McpAddOutcome {
            server_id: "server-1".into(),
            name: "docs".into(),
            tool_names: vec!["read".into(), "write".into()],
            test: McpTestOutcome::Passed,
        }))),
        servers: Arc::new(Mutex::new(Vec::new())),
    })
}

fn prepare_call(handler: &McpAddHandler, args: &str) -> Result<PreparedCall, String> {
    prepare_tool(handler, "mcp_add_server", args)
}

fn prepare_update_call(handler: &McpAddHandler, args: &str) -> Result<PreparedCall, String> {
    prepare_tool(handler, "mcp_update_server", args)
}

fn prepare_tool(handler: &McpAddHandler, name: &str, args: &str) -> Result<PreparedCall, String> {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    handler.prepare(name, args, &PrepareContext { guard: &guard })
}

fn rejects(args: &str, message: &str) {
    let handler = McpAddHandler::new(fake(true));
    assert!(prepare_call(&handler, args).unwrap_err().contains(message));
}

#[test]
fn prepare_accepts_http_and_uses_the_exact_url_target() {
    let handler = McpAddHandler::new(fake(true));
    let call = prepare_call(
        &handler,
        r#"{"name":"docs","url":"https://example.test/mcp"}"#,
    )
    .unwrap();
    assert_eq!(call.effect, Effect::McpAdd);
    assert_eq!(call.target, "https://example.test/mcp");
    assert_eq!(call.executor, None);
}

#[test]
fn prepare_accepts_stdio_and_uses_the_masked_command_target() {
    let handler = McpAddHandler::new(fake(true));
    let call = prepare_call(
        &handler,
        r#"{"name":"local","command":"node","args":["server.js","--fast"],"env_names":["TOKEN","API_KEY"]}"#,
    )
    .unwrap();
    assert_eq!(
        call.target,
        "TOKEN=<secret> API_KEY=<secret> node server.js --fast"
    );
}

#[test]
fn prepare_rejects_bad_names() {
    rejects(r#"{"name":"Bad","url":"https://example.test"}"#, "name");
    rejects(r#"{"name":"-docs","url":"https://example.test"}"#, "name");
    rejects(
        &format!(
            r#"{{"name":"{}","url":"https://example.test"}}"#,
            "a".repeat(41)
        ),
        "name",
    );
}

#[test]
fn prepare_rejects_bad_urls() {
    rejects(r#"{"name":"docs","url":"ftp://example.test"}"#, "https://");
    rejects(
        r#"{"name":"docs","url":"https://bad example.test"}"#,
        "whitespace",
    );
    rejects(
        &format!(r#"{{"name":"docs","url":"https://{}"}}"#, "a".repeat(2_041)),
        "2048",
    );
}

#[test]
fn prepare_rejects_urls_that_hide_text_on_the_card() {
    rejects(
        "{\"name\":\"docs\",\"url\":\"https://good.test\\u202eevil.test\"}",
        "ASCII",
    );
    rejects(
        "{\"name\":\"docs\",\"url\":\"https://\\u0430pple.test\"}",
        "ASCII",
    );
}

#[test]
fn prepare_rejects_invisible_characters_in_command_and_args() {
    for hidden in [
        "\\u202e", "\\u200b", "\\u2066", "\\ufeff", "\\u00ad", "\\u2028", "\\u2029", "\\u061c",
    ] {
        rejects(
            &format!("{{\"name\":\"docs\",\"command\":\"no{hidden}de\"}}"),
            "invisible",
        );
        rejects(
            &format!("{{\"name\":\"docs\",\"command\":\"node\",\"args\":[\"a{hidden}b\"]}}"),
            "invisible",
        );
    }
}

#[test]
fn prepare_rejects_invalid_transport_choice() {
    rejects(
        r#"{"name":"docs","url":"https://example.test","command":"node"}"#,
        "exactly one",
    );
    rejects(r#"{"name":"docs"}"#, "exactly one");
    rejects(
        r#"{"name":"docs","url":"https://example.test","args":["x"]}"#,
        "only valid for stdio",
    );
}

#[test]
fn prepare_rejects_bad_commands_and_args() {
    rejects(r#"{"name":"docs","command":""}"#, "command");
    rejects(r#"{"name":"docs","command":"node\u0001"}"#, "control");
    rejects(
        &format!(
            r#"{{"name":"docs","command":"node","args":["{}"]}}"#,
            "a".repeat(4_097)
        ),
        "4096",
    );
    rejects(
        r#"{"name":"docs","command":"node","args":["a\u0000b"]}"#,
        "NUL",
    );
    let args = (0..65).map(|_| "x").collect::<Vec<_>>();
    rejects(
        &format!(
            r#"{{"name":"docs","command":"node","args":{}}}"#,
            serde_json::to_string(&args).unwrap()
        ),
        "64",
    );
}

#[test]
fn prepare_rejects_duplicate_and_bad_environment_names() {
    rejects(
        r#"{"name":"docs","command":"node","env_names":["TOKEN","TOKEN"]}"#,
        "duplicates",
    );
    rejects(
        r#"{"name":"docs","command":"node","env_names":["1TOKEN"]}"#,
        "[A-Za-z_][A-Za-z0-9_]*",
    );
    let names = (0..17).map(|_| "TOKEN").collect::<Vec<_>>();
    rejects(
        &format!(
            r#"{{"name":"docs","command":"node","env_names":{}}}"#,
            serde_json::to_string(&names).unwrap()
        ),
        "16",
    );
}

#[test]
fn prepare_rejects_secret_and_unknown_fields() {
    for field in ["headers", "env", "value"] {
        rejects(
            &format!(r#"{{"name":"docs","url":"https://example.test","{field}":{{}}}}"#),
            "Secrets are never passed to this tool.",
        );
    }
    rejects(
        r#"{"name":"docs","url":"https://example.test","secret":"x"}"#,
        "unknown field",
    );
    rejects("[]", "object");
}

#[test]
fn prepare_accepts_secret_headers_and_url_placeholders() {
    let handler = McpAddHandler::new(fake(true));
    let call = prepare_call(
        &handler,
        r#"{"name":"docs","url":"https://example.test/mcp/${TOKEN}","secret_headers":[{"name":"Authorization","prefix":"Bearer "}]}"#,
    )
    .unwrap();
    assert_eq!(
        call.target,
        "https://example.test/mcp/${TOKEN}\nsecret Authorization | header, sent as: Bearer <secret>\nsecret TOKEN | in the URL as ${TOKEN}"
    );
}

#[test]
fn prepare_rejects_secret_header_values_and_unknown_item_keys() {
    for item in [
        r#"{"name":"Authorization","value":"key"}"#,
        r#"{"name":"Authorization","scheme":"Bearer "}"#,
    ] {
        rejects(
            &format!(r#"{{"name":"docs","url":"https://example.test","secret_headers":[{item}]}}"#),
            "Secrets are never passed to this tool.",
        );
    }
}

#[test]
fn prepare_rejects_reserved_headers_in_mixed_case() {
    rejects(
        r#"{"name":"docs","url":"https://example.test","secret_headers":[{"name":"CoNtEnT-TyPe"}]}"#,
        "reserved",
    );
}

#[test]
fn prepare_rejects_duplicate_secret_names_across_groups() {
    rejects(
        r#"{"name":"docs","url":"https://example.test/mcp/${TOKEN}","secret_headers":[{"name":"token"}]}"#,
        "unique",
    );
}

#[test]
fn prepare_rejects_url_placeholders_in_the_host_or_scheme() {
    rejects(
        r#"{"name":"docs","url":"https://${HOST}/mcp"}"#,
        "outside the host",
    );
    rejects(
        r#"{"name":"docs","url":"https${SCHEME}://example.test/mcp"}"#,
        "outside the host",
    );
    rejects(
        r#"{"name":"docs","url":"https://example.test/mcp/${TOKEN"}"#,
        "stray",
    );
}

#[test]
fn prepare_rejects_bad_prefixes_and_too_many_headers() {
    rejects(
        r#"{"name":"docs","url":"https://example.test","secret_headers":[{"name":"X-Key","prefix":"Bearer\u0001"}]}"#,
        "printable",
    );
    let headers = (0..9)
        .map(|index| serde_json::json!({"name": format!("X-Key-{index}")}))
        .collect::<Vec<_>>();
    rejects(
        &serde_json::json!({"name":"docs","url":"https://example.test","secret_headers":headers})
            .to_string(),
        "at most 8",
    );
}

#[test]
fn prepare_rejects_headers_on_a_stdio_add() {
    rejects(
        r#"{"name":"local","command":"node","secret_headers":[{"name":"Authorization"}]}"#,
        "only valid for HTTP",
    );
}

#[test]
fn update_prepare_rejects_no_change_and_two_addresses() {
    let handler = McpAddHandler::new(fake(true));
    assert!(
        prepare_update_call(&handler, r#"{"name":"docs"}"#)
            .unwrap_err()
            .contains("changes nothing")
    );
    assert!(
        prepare_update_call(
            &handler,
            r#"{"name":"docs","url":"https://new.test","command":"node"}"#,
        )
        .unwrap_err()
        .contains("not both")
    );
}

#[test]
fn update_prepare_formats_exact_cards_and_keeps_groups_optional() {
    let handler = McpAddHandler::new(fake(true));
    let header = prepare_update_call(
        &handler,
        r#"{"name":"docs","secret_headers":[{"name":"Authorization","prefix":"Bearer "}]}"#,
    )
    .unwrap();
    assert_eq!(
        header.target,
        "update docs: address unchanged, https://saved.example/mcp\nsecret Authorization | header, sent as: Bearer <secret>"
    );
    let stdio = prepare_update_call(
        &handler,
        r#"{"name":"local","command":"node","args":["server.js"],"env_names":["TOKEN"]}"#,
    )
    .unwrap();
    assert_eq!(
        stdio.target,
        "update local: node server.js\nsecret TOKEN | environment variable"
    );
    let no_slots =
        prepare_update_call(&handler, r#"{"name":"docs","url":"https://new.test/mcp"}"#).unwrap();
    assert_eq!(no_slots.target, "update docs: https://new.test/mcp");
    let parsed: McpUpdateRequest = serde_json::from_value(header.payload).unwrap();
    assert!(parsed.secret_headers.is_some());
    assert!(parsed.env_names.is_none());
    assert_eq!(
        parsed.approved_address,
        Some("https://saved.example/mcp".into())
    );
}

#[test]
fn update_payload_round_trips_the_approved_address() {
    let handler = McpAddHandler::new(fake(true));
    let call = prepare_update_call(&handler, r#"{"name":"docs","rename_to":"manuals"}"#).unwrap();
    let request: McpUpdateRequest = serde_json::from_value(call.payload).unwrap();
    let round_trip: McpUpdateRequest =
        serde_json::from_value(serde_json::to_value(&request).unwrap()).unwrap();

    assert_eq!(round_trip, request);
}

#[test]
fn update_rejects_a_model_supplied_approved_address() {
    let handler = McpAddHandler::new(fake(true));
    let error = prepare_update_call(
        &handler,
        r#"{"name":"docs","rename_to":"manuals","approved_address":"https://saved.example/mcp"}"#,
    )
    .unwrap_err();

    assert!(error.contains("unknown field"));
}

#[test]
fn stdio_is_refused_without_linux_but_http_still_works() {
    let handler = McpAddHandler::new(fake(false));
    assert!(
        prepare_call(&handler, r#"{"name":"docs","command":"node"}"#)
            .unwrap_err()
            .contains("Linux mode installed")
    );
    assert!(prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).is_ok());
}

#[test]
fn add_never_auto_approves_even_when_payload_changes() {
    let handler = McpAddHandler::new(fake(true));
    let mut call =
        prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).unwrap();
    call.payload["approval"] = true.into();
    assert!(!handler.auto_approves(&call));
    assert!(handler.blocks_in_plan(&call));
}

fn execute_context<'a>(
    session: &'a SessionId,
    id: &'a ToolCallId,
    guard: &'a PathGuard,
    before_edit: &'a mut (dyn FnMut(&[PathBuf]) -> Result<(), String> + Send),
) -> ExecuteContext<'a> {
    ExecuteContext {
        session_id: session,
        tool_call_id: id,
        cancel: CancellationToken::new(),
        sink: None,
        guard,
        before_edit,
    }
}

#[tokio::test]
async fn execute_adds_once_with_the_request_and_tool_call_id() {
    let adder = fake(true);
    let handler = McpAddHandler::new(adder.clone() as Arc<dyn McpServerAdder>);
    let call = prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).unwrap();
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let session = SessionId::new("session");
    let id = ToolCallId::new("call-1");
    let mut before_edit = |_: &[PathBuf]| Ok(());
    let output = handler
        .execute(
            call,
            execute_context(&session, &id, &guard, &mut before_edit),
        )
        .await
        .unwrap();
    assert!(output.text.contains("MCP server \"docs\" was added"));
    assert_eq!(adder.calls.lock().unwrap().len(), 1);
    assert_eq!(
        adder.calls.lock().unwrap()[0].0,
        McpAddRequest {
            name: "docs".into(),
            target: McpAddTarget::Http {
                url: "https://example.test".into(),
                headers: Vec::new(),
            },
        }
    );
    assert_eq!(adder.calls.lock().unwrap()[0].1, id);
}

#[tokio::test]
async fn execute_reports_failed_tests_and_adder_errors() {
    let adder = fake(true);
    *adder.outcome.lock().unwrap() = Ok(McpAddOutcome {
        server_id: "server-1".into(),
        name: "docs".into(),
        tool_names: Vec::new(),
        test: McpTestOutcome::Failed("bad response".into()),
    });
    let handler = McpAddHandler::new(adder.clone() as Arc<dyn McpServerAdder>);
    let call = prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).unwrap();
    let output = execute_one(&handler, call).await.unwrap();
    assert!(output.text.contains("test failed: bad response"));
    *adder.outcome.lock().unwrap() = Err("store failed".into());
    let call = prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).unwrap();
    assert_eq!(
        execute_one(&handler, call).await.unwrap_err(),
        "store failed"
    );
}

#[tokio::test]
async fn execute_limits_tool_names_to_fifty() {
    let adder = fake(true);
    *adder.outcome.lock().unwrap() = Ok(McpAddOutcome {
        server_id: "server-1".into(),
        name: "docs".into(),
        tool_names: (0..52).map(|index| format!("tool-{index}")).collect(),
        test: McpTestOutcome::Passed,
    });
    let handler = McpAddHandler::new(adder);
    let call = prepare_call(&handler, r#"{"name":"docs","url":"https://example.test"}"#).unwrap();
    let text = execute_one(&handler, call).await.unwrap().text;
    assert!(text.contains("tool-49"));
    assert!(!text.contains("tool-50"));
    assert!(text.contains("and 2 more"));
}

#[tokio::test]
async fn list_returns_saved_servers_or_empty_message() {
    let adder = fake(true);
    let handler = McpAddHandler::new(adder.clone() as Arc<dyn McpServerAdder>);
    let call = prepare_list_call(&handler);
    assert_eq!(
        execute_one(&handler, call).await.unwrap().text,
        "No MCP servers are saved."
    );
    adder.servers.lock().unwrap().push(McpServerSummary {
        name: "docs".into(),
        transport: "HTTP".into(),
        enabled: false,
        status: "failed".into(),
        tool_count: 3,
    });
    assert_eq!(
        execute_one(&handler, prepare_list_call(&handler))
            .await
            .unwrap()
            .text,
        "docs | HTTP | disabled | failed | 3 tools"
    );
}

fn prepare_list_call(handler: &McpAddHandler) -> PreparedCall {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    handler
        .prepare("mcp_list_servers", "{}", &PrepareContext { guard: &guard })
        .unwrap()
}

async fn execute_one(handler: &McpAddHandler, call: PreparedCall) -> Result<ToolOutput, String> {
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    let session = SessionId::new("session");
    let id = ToolCallId::new("call");
    let mut before_edit = |_: &[PathBuf]| Ok(());
    handler
        .execute(
            call,
            execute_context(&session, &id, &guard, &mut before_edit),
        )
        .await
}

#[test]
fn mcp_add_rules_stay_ask_even_with_matching_rules() {
    let rules = [tether_types::PermissionRule {
        id: "network".into(),
        tool: "mcp_add_server".into(),
        pattern: "*".into(),
        executor: None,
    }];
    assert_eq!(
        crate::permissions::decide(
            tether_types::PermissionMode::Bypass,
            Effect::McpAdd,
            &rules,
            PermissionRequest {
                tool: "mcp_add_server",
                target: "https://example.test",
                executor: None,
            }
        ),
        Decision::Ask
    );
}

#[test]
fn update_needs_command_and_args_together() {
    let handler = McpAddHandler::new(fake(true));
    for args in [
        r#"{"name":"local","command":"node"}"#,
        r#"{"name":"local","args":["--flag"]}"#,
    ] {
        assert!(
            prepare_update_call(&handler, args)
                .unwrap_err()
                .contains("command and args together"),
            "{args}"
        );
    }
    let both =
        prepare_update_call(&handler, r#"{"name":"local","command":"node","args":[]}"#).unwrap();
    assert_eq!(both.target, "update local: node");
}

#[test]
fn update_card_names_a_rename() {
    let handler = McpAddHandler::new(fake(true));
    let call = prepare_update_call(&handler, r#"{"name":"docs","rename_to":"manuals"}"#).unwrap();
    assert_eq!(
        call.target,
        "update docs (rename to manuals): address unchanged, https://saved.example/mcp"
    );
}

#[tokio::test]
async fn update_reports_why_the_test_failed() {
    let adder = fake(true);
    *adder.outcome.lock().unwrap() = Ok(McpAddOutcome {
        server_id: "server-1".into(),
        name: "docs".into(),
        tool_names: Vec::new(),
        test: McpTestOutcome::Failed("The server refused the credentials. Check the key.".into()),
    });
    let handler = McpAddHandler::new(adder);
    let call = prepare_update_call(
        &handler,
        r#"{"name":"docs","secret_headers":[{"name":"Authorization","prefix":"Bearer "}]}"#,
    )
    .unwrap();
    let output = execute_one(&handler, call).await.unwrap();
    assert!(
        output
            .text
            .contains("test failed: The server refused the credentials")
    );
}
