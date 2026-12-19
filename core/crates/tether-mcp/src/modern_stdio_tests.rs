use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::stdio_tests::{FakeLauncher, Scenario, config};
use crate::{
    McpConnection, McpError, McpServer, McpSession, StdioLaunchFuture, StdioLaunchSpec,
    StdioLauncher, StdioServerConfig, TokioStdioLauncher,
};

struct PendingLauncher;

impl StdioLauncher for PendingLauncher {
    fn launch(&self, _spec: StdioLaunchSpec) -> StdioLaunchFuture {
        Box::pin(std::future::pending())
    }
}

fn methods(launcher: &FakeLauncher) -> Vec<String> {
    launcher
        .writes
        .lock()
        .expect("write lock")
        .iter()
        .filter_map(|value| value.get("method"))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn modern_meta(value: &Value) -> &Value {
    value
        .pointer("/params/_meta")
        .and_then(|meta| meta.get("io.modelcontextprotocol/protocolVersion"))
        .expect("modern protocol version")
}

fn late_answer_config() -> StdioServerConfig {
    let mut config = config();
    config.name = "Modern late answer".to_owned();
    config.command = "sh".to_owned();
    config.args = vec![
        "-c".to_owned(),
        r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *notifications/initialized*) ;;
    *initialize*) printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32602,"message":"unsupported","data":{"supported":["2026-07-28"]}}}\n' "$id" ;;
    *tools/call*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"late"}]}}' "$id"
      sleep 0.1
      printf '\n'
      ;;
    *tools/list*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[]}}\n' "$id" ;;
  esac
done
"#
        .to_owned(),
    ];
    config.env = Vec::new();
    config.cwd = None;
    config
}

#[tokio::test]
async fn supported_error_switches_to_modern_without_discover() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernFast));
    let mut session =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
            .await
            .expect("modern handshake");

    let listing = session
        .list_tools(&CancellationToken::new())
        .await
        .expect("list tools");
    let result = session
        .call_tool("echo", "{}", &CancellationToken::new())
        .await
        .expect("call tool");

    assert_eq!(listing.tools.len(), 0);
    assert_eq!(result.text, "echoed");
    assert_eq!(
        methods(&launcher),
        vec!["initialize", "tools/list", "tools/call"]
    );
    for value in launcher.writes.lock().expect("write lock").iter().skip(1) {
        assert_eq!(modern_meta(value), "2026-07-28");
    }
}

#[tokio::test]
async fn unsupported_error_probes_discover_once() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernDiscover));
    let session = McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
        .await
        .expect("modern handshake");

    assert_eq!(session.protocol_version, "2026-07-28");
    assert_eq!(methods(&launcher), vec!["initialize", "server/discover"]);
}

#[tokio::test]
async fn failed_discover_returns_the_original_initialize_error() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernDiscoverFailure));
    let result =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new()).await;

    assert!(
        matches!(result, Err(McpError::Protocol { message, .. }) if message == "missing protocol version")
    );
    assert_eq!(methods(&launcher), vec!["initialize", "server/discover"]);
}

#[tokio::test]
async fn exited_child_is_not_probed() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernExitAfterInitialize));
    let result =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new()).await;

    assert!(matches!(result, Err(McpError::ServerExited { .. })));
    assert_eq!(methods(&launcher), vec!["initialize"]);
}

#[tokio::test]
async fn initialize_timeout_is_not_probed() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::NeverAnswers));
    let result = McpSession::connect_server_with_timeout(
        McpServer::Stdio(config()),
        McpConnection::Stdio(launcher.clone()),
        CancellationToken::new(),
        Duration::from_millis(10),
    )
    .await;

    assert!(matches!(result, Err(McpError::Timeout { .. })));
    assert_eq!(methods(&launcher), vec!["initialize"]);
}

#[tokio::test]
async fn discover_timeout_returns_the_original_error() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernTimeout));
    let result = McpSession::connect_server_with_timeout(
        McpServer::Stdio(config()),
        McpConnection::Stdio(launcher.clone()),
        CancellationToken::new(),
        Duration::from_millis(10),
    )
    .await;

    assert!(
        matches!(result, Err(McpError::Protocol { message, .. }) if message == "missing protocol version")
    );
    assert_eq!(methods(&launcher), vec!["initialize", "server/discover"]);
}

#[tokio::test]
async fn newer_discovered_version_is_reported() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernNewer));
    let result = McpSession::connect_stdio(config(), launcher, CancellationToken::new()).await;

    assert!(matches!(
        result,
        Err(McpError::Protocol { message, .. })
            if message == "the server needs a newer MCP protocol version than Tether supports"
    ));
}

#[tokio::test]
async fn modern_result_type_is_checked_and_absent_is_complete() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernFast));
    let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .expect("modern handshake");
    session
        .call_tool("echo", "{}", &CancellationToken::new())
        .await
        .expect("absent result type");

    for (scenario, expected) in [
        (
            Scenario::ModernInputRequired,
            "the server asked for input, which Tether does not support",
        ),
        (Scenario::ModernBogus, "unknown result type"),
    ] {
        let launcher = Arc::new(FakeLauncher::new(scenario));
        let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
            .await
            .expect("modern handshake");
        let result = session
            .call_tool("echo", "{}", &CancellationToken::new())
            .await;
        assert!(matches!(result, Err(McpError::Protocol { message, .. }) if message == expected));
    }
}

#[tokio::test]
async fn modern_cancel_writes_cancelled_notification() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernCancel));
    let mut session =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
            .await
            .expect("modern handshake");
    let cancel = CancellationToken::new();
    cancel.cancel();

    let result = session.list_tools(&cancel).await;
    assert!(matches!(result, Err(McpError::Cancelled { .. })));
    let writes = launcher.writes.lock().expect("write lock");
    let cancelled = writes
        .iter()
        .find(|value| value["method"] == "notifications/cancelled")
        .expect("cancel notification");
    assert_eq!(
        cancelled["params"],
        json!({"requestId": 2, "reason": "cancelled"})
    );
}

#[tokio::test]
async fn modern_call_timeout_is_bounded() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernCancel));
    let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .expect("modern handshake");
    session.set_timeout(Duration::from_millis(50));

    let result = tokio::time::timeout(
        Duration::from_secs(2),
        session.call_tool("echo", "{}", &CancellationToken::new()),
    )
    .await
    .expect("modern call should finish");

    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn modern_late_answer_is_discarded_before_next_request() {
    let mut session = McpSession::connect_stdio(
        late_answer_config(),
        Arc::new(TokioStdioLauncher),
        CancellationToken::new(),
    )
    .await
    .expect("modern handshake");
    session.set_timeout(Duration::from_millis(50));

    let result = tokio::time::timeout(
        Duration::from_secs(2),
        session.call_tool("echo", "{}", &CancellationToken::new()),
    )
    .await
    .expect("modern call should finish");
    assert!(matches!(result, Err(McpError::Timeout { .. })));

    session.set_timeout(Duration::from_millis(200));
    let listing = tokio::time::timeout(
        Duration::from_secs(2),
        session.list_tools(&CancellationToken::new()),
    )
    .await
    .expect("modern list should finish")
    .expect("modern list should succeed");

    assert_eq!(listing.tools.len(), 0);
}

#[tokio::test]
async fn stdio_launch_timeout_is_bounded() {
    let result = tokio::time::timeout(
        Duration::from_secs(2),
        McpSession::connect_server_with_timeout(
            McpServer::Stdio(config()),
            McpConnection::Stdio(Arc::new(PendingLauncher)),
            CancellationToken::new(),
            Duration::from_millis(50),
        ),
    )
    .await
    .expect("stdio connect should finish");

    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn legacy_cancel_does_not_write_cancelled_notification() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::Normal));
    let mut session =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
            .await
            .expect("legacy handshake");
    let cancel = CancellationToken::new();
    cancel.cancel();

    let result = session.list_tools(&cancel).await;
    assert!(matches!(result, Err(McpError::Cancelled { .. })));
    assert!(!methods(&launcher).contains(&"notifications/cancelled".to_owned()));
}

#[tokio::test]
async fn stdio_errors_and_debug_output_do_not_leak_command_values() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::ModernDiscoverFailure));
    let error = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .err()
        .expect("discover should fail");
    let debug = format!("{error:?}");
    assert!(!debug.contains("node"));
    assert!(!debug.contains("server.js"));
    assert!(!debug.contains("hidden-value"));
}
