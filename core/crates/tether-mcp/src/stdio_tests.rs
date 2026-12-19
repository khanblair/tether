use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tether_secrets::Secret;
use tokio::sync::Notify;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    McpError, McpServer, McpSession, StdioChild, StdioFuture, StdioLaunchFuture, StdioLaunchSpec,
    StdioLauncher, StdioServerConfig,
};

#[derive(Clone, Copy)]
pub(crate) enum Scenario {
    Normal,
    Error,
    Timeout,
    NeverAnswers,
    PingError,
    Exit,
    HugeLine,
    ModernFast,
    ModernDiscover,
    ModernDiscoverFailure,
    ModernExitAfterInitialize,
    ModernTimeout,
    ModernNewer,
    ModernInputRequired,
    ModernBogus,
    ModernCancel,
}

pub(crate) struct FakeLauncher {
    pub(crate) scenario: Scenario,
    pub(crate) writes: Arc<Mutex<Vec<Value>>>,
    pub(crate) specs: Arc<Mutex<Vec<StdioLaunchSpec>>>,
    pub(crate) closed: Arc<Mutex<bool>>,
    pub(crate) order: Arc<Mutex<Vec<&'static str>>>,
    pub(crate) call_started: Arc<Notify>,
}

impl FakeLauncher {
    pub(crate) fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            writes: Arc::new(Mutex::new(Vec::new())),
            specs: Arc::new(Mutex::new(Vec::new())),
            closed: Arc::new(Mutex::new(false)),
            order: Arc::new(Mutex::new(Vec::new())),
            call_started: Arc::new(Notify::new()),
        }
    }
}

impl StdioLauncher for FakeLauncher {
    fn launch(&self, spec: StdioLaunchSpec) -> StdioLaunchFuture {
        let scenario = self.scenario;
        let writes = Arc::clone(&self.writes);
        let (input_tx, input_rx) = mpsc::channel(8);
        let (output_tx, output_rx) = mpsc::channel(8);
        let closed = Arc::clone(&self.closed);
        let order = Arc::clone(&self.order);
        let call_started = Arc::clone(&self.call_started);
        self.specs.lock().expect("spec lock").push(spec);
        tokio::spawn(fake_server(scenario, input_rx, output_tx, call_started));
        Box::pin(async move {
            Ok(Box::new(FakeChild {
                input: Some(input_tx),
                output: output_rx,
                writes,
                closed,
                order,
            }) as Box<dyn StdioChild>)
        })
    }
}

struct FakeChild {
    input: Option<mpsc::Sender<Vec<u8>>>,
    output: mpsc::Receiver<String>,
    writes: Arc<Mutex<Vec<Value>>>,
    closed: Arc<Mutex<bool>>,
    order: Arc<Mutex<Vec<&'static str>>>,
}

impl StdioChild for FakeChild {
    #[expect(clippy::excessive_nesting)]
    fn write_stdin(&mut self, bytes: &[u8]) -> StdioFuture<'_, ()> {
        let value = serde_json::from_slice(bytes).expect("JSON request");
        let input = self.input.clone();
        let bytes = bytes.to_vec();
        Box::pin(async move {
            let result = input
                .ok_or("stdin closed".to_owned())?
                .send(bytes)
                .await
                .map_err(|_| "server closed stdin".to_owned());
            result.map(|()| {
                self.writes.lock().expect("write lock").push(value);
            })
        })
    }

    fn read_stdout_line(&mut self) -> StdioFuture<'_, Option<String>> {
        Box::pin(async move { Ok(self.output.recv().await) })
    }

    fn stderr_tail(&self) -> String {
        "server log tail".to_owned()
    }

    fn close_stdin(&mut self) -> StdioFuture<'_, ()> {
        self.input.take();
        let closed = Arc::clone(&self.closed);
        let order = Arc::clone(&self.order);
        Box::pin(async move {
            order.lock().expect("order lock").push("stdin");
            *closed.lock().expect("close lock") = true;
            Ok(())
        })
    }

    fn wait(&mut self) -> StdioFuture<'_, ()> {
        let order = Arc::clone(&self.order);
        Box::pin(async move {
            order.lock().expect("order lock").push("wait");
            Err("still running".to_owned())
        })
    }

    fn kill(&mut self) -> StdioFuture<'_, ()> {
        let order = Arc::clone(&self.order);
        Box::pin(async move {
            order.lock().expect("order lock").push("kill");
            Ok(())
        })
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "The fake server deliberately covers several JSON-RPC test scenarios"
)]
#[expect(
    clippy::too_many_lines,
    reason = "The fake server keeps all protocol scenarios in one script."
)]
async fn fake_server(
    scenario: Scenario,
    mut input: mpsc::Receiver<Vec<u8>>,
    output: mpsc::Sender<String>,
    call_started: Arc<Notify>,
) {
    if is_modern(scenario) {
        modern_fake_server(scenario, &mut input, &output, call_started).await;
        return;
    }
    while let Some(bytes) = input.recv().await {
        let value: Value = serde_json::from_slice(&bytes).expect("request JSON");
        let method = value["method"].as_str().unwrap_or_default();
        let Some(id) = value.get("id") else {
            continue;
        };
        match scenario {
            Scenario::Exit => return,
            Scenario::HugeLine => {
                drop(output.send("x".repeat(1024 * 1024 + 1)).await);
                return;
            }
            Scenario::Timeout if method == "tools/list" => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Scenario::NeverAnswers if method == "initialize" => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            _ => {}
        }
        if method == "initialize" {
            send(&output, json!({"jsonrpc":"2.0","id":999,"result":{}})).await;
            send(&output, json!({"jsonrpc":"2.0","id":77,"method":"ping"})).await;
            send(
                &output,
                json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":"2025-06-18"}}),
            )
            .await;
        } else if method == "ping" && matches!(scenario, Scenario::PingError) {
            send(
                &output,
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":"ping failed"}}),
            )
            .await;
        } else if method == "tools/list" {
            send(
                &output,
                json!({"jsonrpc":"2.0","id":id,"result":{"tools":[{"name":"echo","inputSchema":{"type":"object"}}]}}),
            )
            .await;
        } else if method == "tools/call" && matches!(scenario, Scenario::Error) {
            send(
                &output,
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":"tool failed"}}),
            )
            .await;
        } else {
            send(
                &output,
                json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":"echoed"}]}}),
            )
            .await;
        }
    }
}

fn is_modern(scenario: Scenario) -> bool {
    !matches!(
        scenario,
        Scenario::Normal
            | Scenario::Error
            | Scenario::Timeout
            | Scenario::NeverAnswers
            | Scenario::PingError
            | Scenario::Exit
            | Scenario::HugeLine
    )
}

#[expect(clippy::excessive_nesting)]
async fn modern_fake_server(
    scenario: Scenario,
    input: &mut mpsc::Receiver<Vec<u8>>,
    output: &mpsc::Sender<String>,
    call_started: Arc<Notify>,
) {
    while let Some(bytes) = input.recv().await {
        let value: Value = serde_json::from_slice(&bytes).expect("request JSON");
        let method = value["method"].as_str().unwrap_or_default();
        if method == "initialize" {
            modern_initialize(scenario, &value, output).await;
            if matches!(scenario, Scenario::ModernExitAfterInitialize) {
                return;
            }
            continue;
        }
        if method == "notifications/cancelled" {
            assert_eq!(value["params"]["reason"], "cancelled");
            continue;
        }
        if !valid_modern_request(&value) {
            send(
                output,
                json!({"jsonrpc":"2.0","id":value.get("id"),"error":{"code":-32602,"message":"invalid request"}}),
            )
            .await;
            continue;
        }
        if method == "tools/call" && matches!(scenario, Scenario::ModernCancel) {
            call_started.notify_one();
            continue;
        }
        modern_result(scenario, &value, output).await;
    }
}

async fn modern_initialize(scenario: Scenario, request: &Value, output: &mpsc::Sender<String>) {
    let result = if matches!(scenario, Scenario::ModernFast) {
        json!({"data":{"supported":["2026-07-28"]}})
    } else {
        json!({})
    };
    let code = if matches!(scenario, Scenario::ModernFast) {
        -32602
    } else {
        -32601
    };
    send(
        output,
        json!({"jsonrpc":"2.0","id":request.get("id"),"error":{"code":code,"message":"unsupported","data":result["data"]}}),
    )
    .await;
}

#[expect(clippy::cognitive_complexity)]
async fn modern_result(scenario: Scenario, request: &Value, output: &mpsc::Sender<String>) {
    let method = request["method"].as_str().unwrap_or_default();
    if method == "server/discover" {
        if matches!(scenario, Scenario::ModernTimeout) {
            tokio::time::sleep(Duration::from_millis(100)).await;
            return;
        }
        if matches!(scenario, Scenario::ModernDiscoverFailure) {
            send(
                output,
                json!({"jsonrpc":"2.0","id":request.get("id"),"error":{"code":-32601,"message":"not found"}}),
            )
            .await;
            return;
        }
        let versions = if matches!(scenario, Scenario::ModernNewer) {
            vec!["2027-01-01"]
        } else {
            vec!["2026-07-28"]
        };
        send(
            output,
            json!({"jsonrpc":"2.0","id":request.get("id"),"result":{"supportedVersions":versions}}),
        )
        .await;
        return;
    }
    let mut result = if method == "tools/list" {
        json!({"tools":[]})
    } else if method == "tools/call" {
        json!({"content":[{"type":"text","text":"echoed"}]})
    } else {
        json!({})
    };
    if matches!(scenario, Scenario::ModernInputRequired) {
        result["resultType"] = json!("input_required");
    }
    if matches!(scenario, Scenario::ModernBogus) {
        result["resultType"] = json!("bogus");
    }
    send(
        output,
        json!({"jsonrpc":"2.0","id":request.get("id"),"result":result}),
    )
    .await;
}

fn valid_modern_request(value: &Value) -> bool {
    let Some(meta) = value.pointer("/params/_meta").and_then(Value::as_object) else {
        return false;
    };
    value.get("method").and_then(Value::as_str) != Some("initialize")
        && meta
            .get("io.modelcontextprotocol/protocolVersion")
            .and_then(Value::as_str)
            == Some("2026-07-28")
        && meta.get("io.modelcontextprotocol/clientInfo").is_some()
        && meta
            .get("io.modelcontextprotocol/clientCapabilities")
            .is_some()
}

async fn send(output: &mpsc::Sender<String>, value: Value) {
    drop(output.send(value.to_string()).await);
}

pub(crate) fn config() -> StdioServerConfig {
    StdioServerConfig {
        name: "Local Server".into(),
        command: "node".into(),
        args: vec!["server.js".into(), "a value".into()],
        env: vec![("TOKEN".into(), Secret::from_text("hidden-value"))],
        cwd: Some("/workspace".into()),
    }
}

#[tokio::test]
async fn stdio_handshake_lists_tools_calls_tool_and_handles_ping_interleaving() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::Normal));
    let mut session =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
            .await
            .expect("stdio handshake");
    let listing = session
        .list_tools(&CancellationToken::new())
        .await
        .expect("tools list");
    assert_eq!(listing.tools[0].name, "echo");
    session.ping(&CancellationToken::new()).await.expect("ping");
    let result = session
        .call_tool("echo", "{}", &CancellationToken::new())
        .await
        .expect("tool call");
    assert_eq!(result.text, "echoed");
    let writes = launcher.writes.lock().expect("write lock");
    assert!(
        writes
            .iter()
            .any(|value| value["id"] == 77 && value["result"] == json!({}))
    );
    assert!(
        writes
            .iter()
            .any(|value| value["method"] == "notifications/initialized")
    );
    assert_eq!(
        launcher.specs.lock().expect("spec lock")[0].env[0].1,
        "hidden-value"
    );
    assert_eq!(
        launcher.specs.lock().expect("spec lock")[0]
            .cwd
            .as_deref()
            .and_then(std::path::Path::to_str),
        Some("/workspace")
    );
}

#[tokio::test]
async fn ping_returns_an_error_for_a_json_rpc_error_reply() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::PingError));
    let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .expect("stdio handshake");
    assert!(matches!(
        session.ping(&CancellationToken::new()).await,
        Err(McpError::Protocol { message, .. }) if message == "ping failed"
    ));
}

#[tokio::test]
async fn handshake_timeout_is_typed_and_bounded() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::NeverAnswers));
    let result = McpSession::connect_server_with_timeout(
        McpServer::Stdio(config()),
        crate::McpConnection::Stdio(launcher),
        CancellationToken::new(),
        Duration::from_millis(10),
    )
    .await;
    assert!(matches!(result, Err(McpError::Timeout { .. })));
}

#[tokio::test]
async fn stdio_error_response_is_rendered_as_tool_error() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::Error));
    let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .expect("stdio handshake");
    let result = session
        .call_tool("echo", "{}", &CancellationToken::new())
        .await
        .expect("tool error response");
    assert!(result.is_error);
    assert_eq!(result.text, "tool failed");
}

#[tokio::test]
async fn stdio_request_timeout_and_server_exit_are_typed() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::Timeout));
    let mut session = McpSession::connect_stdio(config(), launcher, CancellationToken::new())
        .await
        .expect("stdio handshake");
    session.set_timeout(Duration::from_millis(10));
    assert!(matches!(
        session.list_tools(&CancellationToken::new()).await,
        Err(McpError::Timeout { .. })
    ));

    let exit = Arc::new(FakeLauncher::new(Scenario::Exit));
    let result = McpSession::connect_stdio(config(), exit, CancellationToken::new()).await;
    assert!(matches!(
        result,
        Err(McpError::ServerExited { stderr, .. }) if stderr == "server log tail"
    ));
}

#[tokio::test]
async fn stdio_huge_line_is_rejected_and_close_waits_after_closing_stdin() {
    let launcher = Arc::new(FakeLauncher::new(Scenario::HugeLine));
    let result = McpSession::connect_stdio(config(), launcher, CancellationToken::new()).await;
    assert!(
        matches!(result, Err(McpError::Protocol { message, .. }) if message.contains("one MiB"))
    );

    let launcher = Arc::new(FakeLauncher::new(Scenario::Normal));
    let mut session =
        McpSession::connect_stdio(config(), launcher.clone(), CancellationToken::new())
            .await
            .expect("stdio handshake");
    session.close().await.expect("clean close");
    assert!(*launcher.closed.lock().expect("close lock"));
    assert_eq!(
        *launcher.order.lock().expect("order lock"),
        vec!["stdin", "wait", "kill"]
    );
}

#[test]
fn stdio_config_debug_and_approval_command_redact_secrets() {
    let config = config();
    let debug = format!("{config:?}");
    assert!(!debug.contains("hidden-value"));
    let command = config.display_command();
    assert!(command.contains("TOKEN=<secret> node server.js"));
    assert!(!command.contains("hidden-value"));
}

#[cfg(unix)]
#[expect(
    clippy::excessive_nesting,
    reason = "Real-child tests contain bounded polling and process assertions."
)]
mod real_child_tests {
    use std::process::Command;
    use std::sync::Arc;
    use std::time::Duration;

    use tether_secrets::Secret;
    use tokio_util::sync::CancellationToken;

    use crate::{
        McpError, McpSession, StdioLaunchSpec, StdioLauncher, StdioServerConfig, TokioStdioLauncher,
    };

    fn spec(script: &str, env: Vec<(String, String)>) -> StdioLaunchSpec {
        StdioLaunchSpec {
            command: "sh".to_owned(),
            args: vec!["-c".to_owned(), script.to_owned()],
            env,
            cwd: None,
        }
    }

    fn server(script: &str) -> StdioServerConfig {
        StdioServerConfig {
            name: "real stdio".to_owned(),
            command: "sh".to_owned(),
            args: vec!["-c".to_owned(), script.to_owned()],
            env: vec![("TOKEN".to_owned(), Secret::from_text("hidden-value"))],
            cwd: None,
        }
    }

    #[tokio::test]
    async fn real_child_handles_unknown_ids_notifications_and_out_of_order_messages() {
        let mut session = McpSession::connect_stdio(
            server(
                r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *notifications/initialized*) ;;
    *initialize*)
      printf '%s\n' '{"jsonrpc":"2.0","id":999,"result":{}}'
      printf '%s\n' '{"jsonrpc":"2.0","method":"notice"}'
      printf '%s\n' '{"jsonrpc":"2.0","id":77,"method":"ping"}'
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18"}}\n' "$id"
      ;;
    *tools/list*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[]}}\n' "$id" ;;
    *) ;;
  esac
done
"#,
            ),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("real handshake");
        let listing = session
            .list_tools(&CancellationToken::new())
            .await
            .expect("real tools list");
        assert_eq!(listing.tools.len(), 0);
        session.close().await.expect("real close");
    }

    #[tokio::test]
    async fn real_child_rejects_a_line_over_one_mib() {
        let result = McpSession::connect_stdio(
            server("head -c 1048577 /dev/zero | tr '\\0' x"),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await;
        assert!(result.is_err(), "oversized line was accepted");
    }

    #[tokio::test]
    async fn real_child_clears_inherited_environment() {
        let launcher = TokioStdioLauncher;
        let mut child = launcher
            .launch(spec(
                "env",
                vec![("TETHER_TEST_ENV".into(), "configured".into())],
            ))
            .await
            .expect("launch env");
        let mut lines = Vec::new();
        while let Some(line) = child.read_stdout_line().await.expect("env line") {
            lines.push(line);
        }
        assert!(
            lines
                .iter()
                .any(|line| line == "TETHER_TEST_ENV=configured")
        );
        assert!(!lines.iter().any(|line| line.starts_with("TOKEN=")));
    }

    #[tokio::test]
    async fn real_child_stderr_tail_keeps_newest_eight_kib_and_masks_env() {
        let mut child_config = server(
            r#"
head -c 8190 /dev/zero | tr '\0' a >&2
printf '%s' newest >&2
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}'
sleep 0.02
"#,
        );
        child_config.env = vec![("TOKEN".to_owned(), Secret::from_text("hidden-value"))];
        let mut session = McpSession::connect_stdio(
            child_config,
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("stderr handshake");
        let error = session
            .ping(&CancellationToken::new())
            .await
            .expect_err("server exit");
        assert!(
            matches!(error, McpError::ServerExited { stderr, .. } if stderr.len() == 8192 && stderr.ends_with("newest") && !stderr.contains("hidden-value"))
        );
    }

    #[tokio::test]
    async fn partial_line_after_timeout_is_discarded_before_next_response() {
        let mut session = McpSession::connect_stdio(
            server(
                r#"
count=0
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *notifications/initialized*) ;;
    *initialize*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18"}}\n' "$id" ;;
    *tools/list*)
      count=$((count+1))
      if [ "$count" -eq 1 ]; then
        printf '%500s' '' | tr ' ' x
        sleep 0.05
        printf '\n'
      else
        printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[]}}\n' "$id"
      fi
      ;;
  esac
done
"#,
            ),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("partial-line handshake");
        session.set_timeout(Duration::from_millis(10));
        assert!(matches!(
            session.list_tools(&CancellationToken::new()).await,
            Err(McpError::Timeout { .. })
        ));
        tokio::time::sleep(Duration::from_millis(80)).await;
        session.set_timeout(Duration::from_millis(100));
        let result = session.list_tools(&CancellationToken::new()).await;
        assert!(result.is_ok(), "second request: {result:?}");
    }

    #[tokio::test]
    async fn real_child_reports_invalid_utf8_and_mid_session_exit() {
        let invalid = McpSession::connect_stdio(
            server(
                r#"
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}'
sleep 0.02
printf '\377\n'
"#,
            ),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("invalid-utf8 handshake");
        let mut invalid = invalid;
        let error = invalid
            .ping(&CancellationToken::new())
            .await
            .expect_err("invalid UTF-8");
        assert!(matches!(
            error,
            McpError::Stdio { .. } | McpError::ServerExited { .. }
        ));

        let mut exited = McpSession::connect_stdio(
            server("printf '%s\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2025-06-18\"}}'; sleep 0.02"),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("exit handshake");
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(matches!(
            exited.ping(&CancellationToken::new()).await,
            Err(McpError::ServerExited { .. })
        ));
    }

    #[tokio::test]
    async fn cancellation_during_real_stdio_request_is_typed() {
        let mut session = McpSession::connect_stdio(
            server(
                r#"
while IFS= read -r line; do
  case "$line" in
    *initialize*) printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}' ;;
    *tools/list*) sleep 60 ;;
  esac
done
"#,
            ),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("cancel handshake");
        let cancel = CancellationToken::new();
        let request_cancel = cancel.clone();
        let request = tokio::spawn(async move { session.list_tools(&request_cancel).await });
        tokio::time::sleep(Duration::from_millis(10)).await;
        cancel.cancel();
        assert!(matches!(
            request.await.expect("request join"),
            Err(McpError::Cancelled { .. })
        ));
    }

    #[tokio::test]
    async fn close_kills_the_process_group_and_drop_kills_a_child() {
        let mut session = McpSession::connect_stdio(
            server(
                r#"
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}'
sleep 60 & child=$!
printf '%s\n' "$child" >&2
wait
"#,
            ),
            Arc::new(TokioStdioLauncher),
            CancellationToken::new(),
        )
        .await
        .expect("process-group handshake");
        tokio::time::sleep(Duration::from_millis(20)).await;
        let pid = session
            .stdio
            .as_ref()
            .and_then(|child| child.stderr_tail().lines().last()?.parse::<u32>().ok())
            .expect("grandchild pid");
        session.set_timeout(Duration::from_millis(10));
        session.close().await.expect("group close");
        assert!(wait_until_gone(pid).await);

        let launcher = TokioStdioLauncher;
        let child = launcher
            .launch(spec("echo $$ >&2; sleep 60", Vec::new()))
            .await
            .expect("drop child");
        let mut pid = None;
        for _ in 0..20 {
            pid = child.stderr_tail().trim().parse::<u32>().ok();
            if pid.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let pid = pid.expect("leader pid");
        drop(child);
        assert!(wait_until_gone(pid).await);
    }

    /// Waits up to two seconds for a killed process to disappear.
    async fn wait_until_gone(pid: u32) -> bool {
        for _ in 0..200 {
            if process_gone(pid) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        process_gone(pid)
    }

    fn process_gone(pid: u32) -> bool {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map_or(true, |status| !status.success())
    }
}
