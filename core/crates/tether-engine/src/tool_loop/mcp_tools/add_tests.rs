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
    let root = tempfile::tempdir().unwrap();
    let guard = PathGuard::new(root.path()).unwrap();
    handler.prepare("mcp_add_server", args, &PrepareContext { guard: &guard })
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
