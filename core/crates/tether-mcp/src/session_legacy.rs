use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::error::http_error;
use crate::protocol::read_response;
use crate::session::McpSession;
use crate::transport::McpError;

impl McpSession {
    pub(crate) async fn request_legacy(
        &mut self,
        method: &str,
        params: Value,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        let id = self.next_id();
        let body = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        let first =
            tokio::time::timeout(self.timeout, self.request_once(body.clone(), id, cancel)).await;
        let Ok(first) = first else {
            return Err(McpError::Timeout {
                server: self.server_name().to_owned(),
            });
        };
        if matches!(first, Err(McpError::Http { status: 404, .. })) && self.session_id.is_some() {
            self.session_id = None;
            self.initialize(cancel).await?;
            let retry =
                tokio::time::timeout(self.timeout, self.request_once(body, id, cancel)).await;
            return match retry {
                Ok(result) => result,
                Err(_) => Err(McpError::Timeout {
                    server: self.server_name().to_owned(),
                }),
            };
        }
        first
    }

    async fn request_once(
        &self,
        body: Value,
        id: u64,
        cancel: &CancellationToken,
    ) -> Result<Value, McpError> {
        if cancel.is_cancelled() {
            return Err(self.cancelled(id).await);
        }
        let reply = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(self.cancelled(id).await),
            result = self.post(body, true, cancel) => result?,
        };
        if reply.status == 404 {
            return Err(http_error(
                self.server_name(),
                404,
                &reply.headers,
                self.http_config().ok(),
            ));
        }
        if !(200..300).contains(&reply.status) {
            return Err(http_error(
                self.server_name(),
                reply.status,
                &reply.headers,
                self.http_config().ok(),
            ));
        }
        Ok(read_response(reply, id, self, cancel).await?.0)
    }
}
