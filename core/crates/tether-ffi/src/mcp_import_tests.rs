use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{McpImportResult, McpRuntime};
use crate::mcp_types::McpEnvEntryInput;
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};
use tether_mcp::{
    BodyStream, HttpDelete, HttpPost, HttpReply, McpError, McpServerConfig, McpSession,
    McpTransport, TransportFuture,
};
use tether_store::Store;
use tokio_util::sync::CancellationToken;

struct PlainPlatform;

impl SecretsPlatform for PlainPlatform {
    fn wrap(&self, plaintext: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(&self, wrapped: Vec<u8>, _: Vec<u8>) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

fn runtime(dir: &std::path::Path) -> (Arc<McpRuntime>, Arc<SecretVault>, tempfile::TempDir) {
    let temp = tempfile::tempdir_in(dir).unwrap();
    let database = temp.path().join("tether.db");
    let vault = SecretVault::new(
        temp.path().join("secrets").display().to_string(),
        Arc::new(PlainPlatform),
    );
    let runtime = McpRuntime::new(database.to_str().unwrap(), Arc::clone(&vault)).unwrap();
    (runtime, vault, temp)
}

fn result_problem(results: &[McpImportResult], name: &str) -> String {
    results
        .iter()
        .find(|result| result.name == name)
        .and_then(|result| result.problem.clone())
        .unwrap()
}

#[test]
fn preview_and_import_keep_literal_keys_out_of_safe_outputs() {
    let (runtime, vault, temp) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"docs":{"url":"https://example.test/mcp?api_key=literal%2Fkey","headers":{"Authorization":"Bearer literal-header"}}}}"#;

    let preview = runtime.preview_mcp_config(text.to_owned()).unwrap();
    assert!(preview.servers[0].address.contains("api_key=${API_KEY}"));
    assert!(
        preview.servers[0]
            .notes
            .iter()
            .any(|note| note == "key in the URL was saved as a secret")
    );
    assert!(!format!("{preview:?}").contains("literal/key"));
    assert!(!format!("{preview:?}").contains("literal-header"));

    let results = runtime
        .import_mcp_config(text.to_owned(), Vec::new())
        .unwrap();
    assert!(results[0].problem.is_none());
    assert!(!format!("{results:?}").contains("literal/key"));
    assert!(!format!("{results:?}").contains("literal-header"));

    let rows = Store::open(&temp.path().join("tether.db"))
        .unwrap()
        .mcp_server_headers(&results[0].server_id.clone().unwrap())
        .unwrap();
    let url_rows = Store::open(&temp.path().join("tether.db"))
        .unwrap()
        .mcp_server_url_secrets(&results[0].server_id.clone().unwrap())
        .unwrap();
    assert_eq!(
        vault.reveal(&rows[0].secret_ref).unwrap(),
        Some("Bearer literal-header".into())
    );
    assert_eq!(
        vault.reveal(&url_rows[0].secret_ref).unwrap(),
        Some("literal/key".into())
    );
}

#[test]
fn imports_http_and_stdio_servers_and_lists_only_secret_names() {
    let (runtime, vault, temp) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"Remote":{"url":"https://example.test/${KEY}","headers":{"Authorization":"Bearer ${KEY}"},"env":{"IGNORED":"value"}},"Local":{"command":"node","args":["server.js"],"env":{"EXA_API_KEY":"${EXA_API_KEY}","MODE":"prod"}}}}"#;
    let values = vec![
        McpEnvEntryInput {
            name: "KEY".into(),
            value: "remote-key".into(),
        },
        McpEnvEntryInput {
            name: "EXA_API_KEY".into(),
            value: "stdio-key".into(),
        },
    ];

    let results = runtime.import_mcp_config(text.to_owned(), values).unwrap();

    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|result| result.problem.is_none()));
    let views = runtime.list_mcp_servers().unwrap();
    assert_eq!(views.len(), 2);
    assert!(
        views
            .iter()
            .any(|view| view.header_names == ["Authorization"])
    );
    assert!(
        views
            .iter()
            .any(|view| view.env_names == ["EXA_API_KEY", "MODE"])
    );
    assert_eq!(vault.store.references().unwrap().len(), 4);
    assert!(temp.path().join("tether.db").exists());
}

#[test]
fn a_bad_server_does_not_stop_other_servers() {
    let (runtime, _, _) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"bad":{"type":"http"},"good":{"command":"server"}}}"#;

    let results = runtime
        .import_mcp_config(text.to_owned(), Vec::new())
        .unwrap();

    assert_eq!(
        result_problem(&results, "bad"),
        "MCP HTTP server has no URL"
    );
    assert!(
        results
            .iter()
            .any(|result| result.name == "good" && result.server_id.is_some())
    );
}

#[test]
fn imports_a_valid_server_without_values_for_a_skipped_server() {
    let (runtime, _, _) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"good":{"url":"https://example.test/${A}"},"old":{"type":"sse","url":"https://example.test","headers":{"X-Key":"${B}"}}}}"#;
    let values = vec![McpEnvEntryInput {
        name: "A".into(),
        value: "value-a".into(),
    }];

    let results = runtime.import_mcp_config(text.to_owned(), values).unwrap();

    assert!(
        results
            .iter()
            .any(|result| result.name == "good" && result.server_id.is_some())
    );
    assert_eq!(
        result_problem(&results, "old"),
        "legacy SSE and WebSocket servers are not supported"
    );
    assert_eq!(runtime.list_mcp_servers().unwrap().len(), 1);
}

#[test]
fn a_missing_variable_only_blocks_its_server() {
    let (runtime, _, _) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"needs-key":{"url":"https://example.test","headers":{"X-Key":"${MISSING}"}},"local":{"command":"server","env":{"MODE":"prod"}}}}"#;

    let results = runtime
        .import_mcp_config(text.to_owned(), Vec::new())
        .unwrap();

    assert_eq!(
        result_problem(&results, "needs-key"),
        "missing value for one or more variables"
    );
    assert!(
        results
            .iter()
            .any(|result| result.name == "local" && result.server_id.is_some())
    );
}

#[test]
fn failed_secret_validation_leaves_no_vault_entry() {
    let (runtime, vault, _) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"remote":{"url":"https://example.test/${KEY}"}}}"#;
    let values = vec![McpEnvEntryInput {
        name: "KEY".into(),
        value: String::new(),
    }];

    let results = runtime.import_mcp_config(text.to_owned(), values).unwrap();

    assert!(results[0].problem.is_some());
    assert_eq!(vault.store.references().unwrap().len(), 0);
}

#[test]
fn unusable_placeholders_skip_servers_without_adding_variables_or_rows() {
    let (runtime, _, _) = runtime(Path::new("/tmp"));
    let text = r#"{
        "mcpServers": {
            "command-bad": {"command": "run-${COMMAND}"},
            "argument-bad": {"command": "run", "args": ["${ARG}-suffix"]},
            "environment-bad": {"command": "run", "env": {"KEY": "${ENV}-suffix"}},
            "header-bad": {"url": "https://example.test", "headers": {"Authorization": "${HEADER}-suffix"}},
            "header-name-bad": {"url": "https://example.test", "headers": {"X-${HEADER}": "value"}}
        }
    }"#;

    let preview = runtime.preview_mcp_config(text.to_owned()).unwrap();
    assert_eq!(preview.variables, Vec::<String>::new());
    assert!(
        preview
            .servers
            .iter()
            .all(|server| server.problem.is_some())
    );

    let results = runtime
        .import_mcp_config(text.to_owned(), Vec::new())
        .unwrap();
    assert!(results.iter().all(|result| result.server_id.is_none()));
    assert_eq!(runtime.list_mcp_servers().unwrap(), Vec::new());
}

struct RecordingTransport {
    urls: Mutex<Vec<String>>,
}

impl RecordingTransport {
    fn new() -> Self {
        Self {
            urls: Mutex::new(Vec::new()),
        }
    }

    fn initialize_reply() -> HttpReply {
        HttpReply {
            status: 200,
            headers: Vec::new(),
            body: BodyStream::from_chunks(vec![
                br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#.to_vec(),
            ]),
        }
    }
}

impl McpTransport for RecordingTransport {
    fn post(&self, request: HttpPost) -> TransportFuture {
        let first = {
            let mut urls = self.urls.lock().unwrap();
            let first = urls.is_empty();
            urls.push(request.url);
            first
        };
        let reply = if first {
            Self::initialize_reply()
        } else {
            HttpReply {
                status: 202,
                headers: Vec::new(),
                body: BodyStream::from_chunks(Vec::new()),
            }
        };
        Box::pin(async move { Ok(reply) })
    }

    fn delete(&self, _: HttpDelete) -> TransportFuture {
        Box::pin(async {
            Err(McpError::Network {
                server: "test".to_owned(),
                message: "not used".to_owned(),
            })
        })
    }
}

#[test]
fn imports_url_key_into_vault_and_fills_it_for_transport() {
    let (runtime, vault, temp) = runtime(Path::new("/tmp"));
    let text = r#"{"mcpServers":{"docs":{"url":"https://example.test/mcp?api_key=abc%2Fdef%3D"}}}"#;

    let results = runtime
        .import_mcp_config(text.to_owned(), Vec::new())
        .unwrap();
    let server_id = results[0].server_id.as_deref().unwrap();
    let store = Store::open(&temp.path().join("tether.db")).unwrap();
    let server = store.load_mcp_server(server_id).unwrap().unwrap();
    let url_rows = store.mcp_server_url_secrets(server_id).unwrap();
    let secret = vault.reveal(&url_rows[0].secret_ref).unwrap();

    assert_eq!(server.url, "https://example.test/mcp?api_key=${API_KEY}");
    assert_eq!(url_rows[0].name, "API_KEY");
    assert_eq!(secret.as_deref(), Some("abc/def="));
    assert!(!format!("{server:?}").contains("abc/def="));
    assert!(!format!("{url_rows:?}").contains("abc/def="));

    let definition = crate::mcp::definition_from_store(&store, &vault, &server).unwrap();
    let config = McpServerConfig {
        name: definition.name,
        url: definition.url,
        headers: definition.headers,
        url_secrets: definition.url_secrets,
    };
    let recording = Arc::new(RecordingTransport::new());
    let transport: Arc<dyn McpTransport> = recording.clone();
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(McpSession::connect(
            config,
            transport,
            CancellationToken::new(),
        ))
        .unwrap();

    assert_eq!(
        recording.urls.lock().unwrap()[0],
        "https://example.test/mcp?api_key=abc%2Fdef%3D"
    );
}
