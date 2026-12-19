//! MCP 2026-07-28 operations for stdio servers.

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::modern;
use crate::protocol::protocol;
use crate::session::McpSession;
use crate::stdio_session::response_value;
use crate::transport::McpError;
use crate::versions::MODERN_VERSION;

pub(crate) async fn fallback(
    session: &mut McpSession,
    response: Value,
    original: McpError,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    if cancel.is_cancelled() {
        return Err(McpError::Cancelled {
            server: session.server_name().to_owned(),
        });
    }
    if modern::supports_modern(&response) {
        modern::enable(session);
        return Ok(());
    }
    let probe = tokio::time::timeout(session.timeout, discover(session, cancel)).await;
    let versions = match probe {
        Ok(Err(error @ McpError::Cancelled { .. })) => {
            session.discard_stale_stdio_line();
            return Err(error);
        }
        Ok(Err(error @ McpError::ServerExited { .. })) => {
            return Err(error);
        }
        Err(_) => {
            session.discard_stale_stdio_line();
            return Err(original);
        }
        Ok(Err(_)) => return Err(original),
        Ok(Ok(versions)) => versions,
    };
    if versions.iter().any(|version| version == MODERN_VERSION) {
        modern::enable(session);
        return Ok(());
    }
    if modern::needs_newer_version(&versions) {
        return Err(protocol(
            session.server_name(),
            "the server needs a newer MCP protocol version than Tether supports",
        ));
    }
    Err(original)
}

pub(crate) async fn discover(
    session: &mut McpSession,
    cancel: &CancellationToken,
) -> Result<Vec<String>, McpError> {
    let request_id = Value::String("discover-1".to_owned());
    let body = modern::request_body(&request_id, "server/discover", json!({}));
    let response = session
        .stdio_round_trip_raw(body, request_id, cancel, false)
        .await?;
    let result = response
        .get("result")
        .ok_or_else(|| protocol(session.server_name(), "server discovery result"))?;
    modern::check_result_type(result, session.server_name())?;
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

pub(crate) async fn request(
    session: &mut McpSession,
    method: &str,
    params: Value,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let id = session.next_id();
    let body = modern::request_body(&Value::from(id), method, params);
    let response = session
        .stdio_round_trip_raw(body, Value::from(id), cancel, true)
        .await?;
    let result = response_value(&response, session.server_name())?;
    if response.get("error").is_none() {
        modern::check_result_type(&result, session.server_name())?;
    }
    Ok(result)
}
