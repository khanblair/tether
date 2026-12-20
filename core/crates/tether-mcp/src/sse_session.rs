use std::sync::Arc;

use tokio_util::sync::CancellationToken;

use crate::era_cache;
use crate::modern;
use crate::session::{Era, McpSession};
use crate::sse_transport::SseTransport;
use crate::stdio::McpServer;
use crate::transport::McpError;
use crate::versions::LEGACY_VERSION;

#[expect(
    clippy::excessive_nesting,
    reason = "Connect has separate cache, cancellation, and fallback states."
)]
pub(crate) async fn initialize_or_use_era_cache(
    session: &mut McpSession,
    cancel: &CancellationToken,
) -> Result<(), McpError> {
    let cached =
        matches!(&session.server, McpServer::Http(config) if era_cache::contains_url(&config.url));
    if cached {
        session.from_era_cache = true;
        modern::enable(session);
    } else {
        match session.initialize(cancel).await {
            Ok(()) => {}
            Err(
                original @ McpError::Http {
                    status: 400 | 404 | 405,
                    ..
                },
            ) => {
                if cancel.is_cancelled() {
                    return Err(McpError::Cancelled {
                        server: session.server_name().to_owned(),
                    });
                }
                initialize_with_sse(session, cancel, original).await?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

async fn initialize_with_sse(
    session: &mut McpSession,
    cancel: &CancellationToken,
    original: McpError,
) -> Result<(), McpError> {
    let Some(original_transport) = session.transport.take() else {
        return Err(original);
    };
    let sse = Arc::new(SseTransport::new(
        Arc::clone(&original_transport),
        session.timeout,
        session.server_name(),
    ));
    session.transport = Some(sse);
    session.is_sse = true;
    session.era = Era::Legacy;
    LEGACY_VERSION.clone_into(&mut session.protocol_version);
    session.session_id = None;
    if session.initialize(cancel).await.is_ok() {
        return Ok(());
    }
    if let Some(transport) = session.transport.take() {
        transport.close();
    }
    session.transport = Some(original_transport);
    session.is_sse = false;
    session.era = Era::Legacy;
    LEGACY_VERSION.clone_into(&mut session.protocol_version);
    session.session_id = None;
    Err(original)
}
