use std::path::Path;

use tether_store::{BlobStore, Store};
use tether_types::{MessagePart, SessionId};

use super::{SessionRuntime, SessionRuntimeError};
use crate::views::ToolResultFullView;

const MAX_FULL_RESULT_BYTES: usize = 4 * 1024 * 1024;

/// Returns the largest prefix length, at most `limit`, that ends on a UTF-8 boundary.
fn char_boundary_at_or_before(bytes: &[u8], limit: usize) -> usize {
    let mut end = limit;
    while end > 0 && std::str::from_utf8(&bytes[..end]).is_err() {
        end -= 1;
    }
    end
}

#[uniffi::export]
impl SessionRuntime {
    /// Reads an offloaded tool result for a session, capped at 4 MiB.
    ///
    /// # Errors
    /// Returns `NotFound` when the session or result is absent and `Unavailable` when the
    /// blob cannot be read or is not valid UTF-8.
    pub fn tool_result_full(
        &self,
        session_id: &str,
        blob_id: &str,
    ) -> Result<ToolResultFullView, SessionRuntimeError> {
        let store = Store::open(Path::new(&self.database_path))
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let id = SessionId::new(session_id);
        let session = store
            .load_session(&id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .ok_or(SessionRuntimeError::NotFound)?;
        let referenced = store
            .messages(&session.id)
            .map_err(|_| SessionRuntimeError::Unavailable)?
            .into_iter()
            .flat_map(|message| message.parts)
            .any(|part| {
                matches!(
                    part,
                    MessagePart::ToolResult {
                        result_ref: Some(ref reference),
                        ..
                    } if reference == blob_id
                )
            });
        if !referenced {
            return Err(SessionRuntimeError::NotFound);
        }
        let blobs = BlobStore::open(self.files_root.join("blobs"))
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let bytes = blobs
            .get(blob_id)
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        let truncated = bytes.len() > MAX_FULL_RESULT_BYTES;
        let end = if truncated {
            char_boundary_at_or_before(&bytes, MAX_FULL_RESULT_BYTES)
        } else {
            bytes.len()
        };
        let text = String::from_utf8(bytes[..end].to_vec())
            .map_err(|_| SessionRuntimeError::Unavailable)?;
        Ok(ToolResultFullView { text, truncated })
    }
}
