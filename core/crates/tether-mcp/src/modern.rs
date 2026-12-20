use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::era_cache;
use crate::error::http_error;
use crate::protocol::{protocol, read_modern_response_with_id, read_raw_response, read_response};
use crate::session::{Era, McpSession};
use crate::session_support::with_server;
use crate::transport::{HttpPost, McpError};
use crate::versions::{FALLBACK_VERSION, LEGACY_VERSION, MODERN_VERSION};

pub(crate) async fn initialize(
    session: &mut McpSession,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    let id = session.next_id();
    let body = json!({"jsonrpc":"2.0","id":id,"method":"initialize","params":{"protocolVersion":LEGACY_VERSION,"capabilities":{},"clientInfo":{"name":"tether","version":env!("CARGO_PKG_VERSION")}}});
    let reply = session.post(body, false, cancel).await?;
    if !(200..300).contains(&reply.status) {
        return initialize_failed(session, reply, id, cancel).await;
    }
    let (response, session_id) = read_raw_response(reply, id, session, cancel).await?;
    finish_initialize(session, response, session_id, cancel).await
}

async fn finish_initialize(
    session: &mut McpSession,
    response: Value,
    session_id: Option<String>,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    if response.get("error").is_some() {
        return modern_fallback(
            session,
            protocol(session.server_name(), "missing protocol version"),
            &response,
            cancel,
        )
        .await;
    }
    let Some(version) = response.get("protocolVersion").and_then(Value::as_str) else {
        return modern_fallback(
            session,
            protocol(session.server_name(), "missing protocol version"),
            &response,
            cancel,
        )
        .await;
    };
    if version != LEGACY_VERSION && version != FALLBACK_VERSION {
        return Err(protocol(
            session.server_name(),
            "unsupported protocol version",
        ));
    }
    version.clone_into(&mut session.protocol_version);
    session.session_id = session_id;
    let reply = session
        .post(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            true,
            cancel,
        )
        .await?;
    if !(200..300).contains(&reply.status) {
        return Err(http_error(
            session.server_name(),
            reply.status,
            &reply.headers,
            session.http_config().ok(),
        ));
    }
    Ok(())
}

async fn initialize_failed(
    session: &mut McpSession,
    reply: crate::HttpReply,
    id: u64,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    let status = reply.status;
    let original = http_error(
        session.server_name(),
        status,
        &reply.headers,
        session.http_config().ok(),
    );
    // A refusal that is not about the protocol (a wrong key, a rate limit, a server
    // failure) is never retried, even if its body names a newer version.
    if !probe_status(status) {
        return Err(original);
    }
    let response = read_raw_response(reply, id, session, cancel)
        .await
        .ok()
        .map(|(response, _)| response);
    if response.as_ref().is_some_and(supports_modern) {
        enable(session);
        return Ok(());
    }
    let response = response.as_ref().map_or(&Value::Null, |value| value);
    modern_fallback(session, original, response, cancel).await
}

async fn modern_fallback(
    session: &mut McpSession,
    original: McpError,
    response: &Value,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    if supports_modern(response) {
        enable(session);
        return Ok(());
    }
    let Ok(versions) = discover(session, cancel).await else {
        return Err(original);
    };
    if versions.iter().any(|version| version == MODERN_VERSION) {
        enable(session);
        return Ok(());
    }
    if needs_newer_version(&versions) {
        return Err(protocol(
            session.server_name(),
            "the server needs a newer MCP protocol version than Tether supports",
        ));
    }
    Err(original)
}

fn probe_status(status: u16) -> bool {
    matches!(status, 400 | 404 | 405 | 415 | 422)
}

pub(crate) async fn request(
    session: &mut McpSession,
    method: &str,
    params: Value,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let id = session.next_id();
    let request_id = Value::from(id);
    let body = request_body(&request_id, method, params.clone());
    let result = request_once(session, body.clone(), method, id, cancel).await;
    if let Err(McpError::Http { status, .. }) = &result
        && session.from_era_cache
        && probe_status(*status)
    {
        let request = RetryRequest {
            method: method.to_owned(),
            params,
            id,
            body,
        };
        return retry_after_cache_rejection(session, request, cancel).await;
    }
    result
}

struct RetryRequest {
    method: String,
    params: Value,
    id: u64,
    body: Value,
}

async fn request_once(
    session: &McpSession,
    body: Value,
    method: &str,
    id: u64,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let reply = send(session, body, method, cancel).await?;
    if !(200..300).contains(&reply.status) {
        return Err(http_error(
            session.server_name(),
            reply.status,
            &reply.headers,
            session.http_config().ok(),
        ));
    }
    let result = read_response(reply, id, session, cancel).await?.0;
    check_result_type(&result, session.server_name())?;
    Ok(result)
}

async fn retry_after_cache_rejection(
    session: &mut McpSession,
    request: RetryRequest,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let url = session.http_config()?.url.clone();
    era_cache::remove_url(&url);
    session.from_era_cache = false;
    session.era = Era::Legacy;
    LEGACY_VERSION.clone_into(&mut session.protocol_version);
    session.session_id = None;
    session.initialize(cancel).await?;
    if session.era == Era::Modern {
        request_once(session, request.body, &request.method, request.id, cancel).await
    } else {
        session
            .request_legacy(&request.method, request.params, cancel)
            .await
    }
}

pub(crate) async fn discover(
    session: &McpSession,
    cancel: &CancellationToken,
) -> Result<Vec<String>, McpError> {
    let request_id = Value::String("discover-1".to_owned());
    let body = request_body(&request_id, "server/discover", json!({}));
    let reply = send(session, body, "server/discover", cancel).await?;
    if !(200..300).contains(&reply.status) {
        return Err(http_error(
            session.server_name(),
            reply.status,
            &reply.headers,
            session.http_config().ok(),
        ));
    }
    let result = read_modern_response_with_id(reply, request_id, session, cancel)
        .await?
        .0;
    check_result_type(&result, session.server_name())?;
    result
        .get("supportedVersions")
        .and_then(Value::as_array)
        .map(|versions| {
            versions
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .ok_or_else(|| protocol(session.server_name(), "server discovery result"))
}

pub(crate) fn request_body(id: &Value, method: &str, params: Value) -> Value {
    let mut params = params;
    if let Some(object) = params.as_object_mut() {
        object.insert("_meta".to_owned(), metadata());
    }
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
}

pub(crate) fn mcp_name(name: &str) -> String {
    if name.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return name.to_owned();
    }
    format!("=?base64?{}?=", encode_base64(name.as_bytes()))
}

pub(crate) fn supports_modern(value: &Value) -> bool {
    value
        .pointer("/error/data/supported")
        .and_then(Value::as_array)
        .is_some_and(|versions| versions.iter().any(|v| v.as_str() == Some(MODERN_VERSION)))
}

pub(crate) fn needs_newer_version(versions: &[String]) -> bool {
    versions
        .iter()
        .any(|version| version.as_str() > MODERN_VERSION)
}

pub(crate) fn enable(session: &mut McpSession) {
    session.era = Era::Modern;
    MODERN_VERSION.clone_into(&mut session.protocol_version);
    session.session_id = None;
    if !session.from_era_cache
        && !session.is_sse
        && let Ok(config) = session.http_config()
    {
        era_cache::insert_url(&config.url);
    }
}

fn metadata() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": MODERN_VERSION,
        "io.modelcontextprotocol/clientInfo": {
            "name": "tether",
            "version": env!("CARGO_PKG_VERSION")
        },
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

async fn send(
    session: &McpSession,
    body: Value,
    method: &str,
    cancel: &CancellationToken,
) -> Result<crate::HttpReply, McpError> {
    let body = serde_json::to_vec(&body)
        .map_err(|_| protocol(session.server_name(), "cannot encode request"))?;
    let headers = headers(session, method, &body)?;
    let url = session.http_config()?.request_url()?;
    let transport = session
        .transport
        .as_ref()
        .ok_or_else(|| session.stdio_error("HTTP transport is unavailable"))?;
    let reply = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(McpError::Cancelled { server: session.server_name().to_owned() }),
        result = transport.post(HttpPost { url, headers, body }) => result,
    };
    reply.map_err(|error| with_server(error, session.server_name()))
}

fn headers(
    session: &McpSession,
    method: &str,
    body: &[u8],
) -> Result<Vec<(String, String)>, McpError> {
    let value: Value = serde_json::from_slice(body)
        .map_err(|_| protocol(session.server_name(), "cannot encode request"))?;
    let mut headers = session.request_headers(false)?;
    if let Some(version) = headers
        .iter_mut()
        .find(|(name, _)| name.eq_ignore_ascii_case("MCP-Protocol-Version"))
    {
        MODERN_VERSION.clone_into(&mut version.1);
    }
    headers.push(("Mcp-Method".to_owned(), method.to_owned()));
    if method == "tools/call"
        && let Some(name) = value.pointer("/params/name").and_then(Value::as_str)
    {
        headers.push(("Mcp-Name".to_owned(), mcp_name(name)));
    }
    Ok(headers)
}

pub(crate) fn check_result_type(result: &Value, server: &str) -> Result<(), McpError> {
    match result
        .get("resultType")
        .and_then(Value::as_str)
        .unwrap_or("complete")
    {
        "complete" => Ok(()),
        "input_required" => Err(protocol(
            server,
            "the server asked for input, which Tether does not support",
        )),
        _ => Err(protocol(server, "unknown result type")),
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as usize;
        let second = chunk.get(1).copied().map_or(0, usize::from);
        let third = chunk.get(2).copied().map_or(0, usize::from);
        output.push(ALPHABET[first >> 2] as char);
        output.push(ALPHABET[((first & 3) << 4) | (second >> 4)] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[((second & 15) << 2) | (third >> 6)] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[third & 63] as char
        } else {
            '='
        });
    }
    output
}
