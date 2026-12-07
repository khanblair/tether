//! Turns stored image parts into the attachment paths the platform shows.

use std::path::Path;

use crate::{MessagePartView, MessageView};

/// Points each stored image part at its attachment file for this session.
pub(super) fn with_image_paths(
    mut view: MessageView,
    attachments: &Path,
    session_id: &str,
) -> MessageView {
    for part in &mut view.parts {
        if let MessagePartView::ImageRef {
            blob_hash,
            media_type,
            path,
        } = part
        {
            *path = crate::attachments::path(attachments, session_id, blob_hash, media_type)
                .to_string_lossy()
                .into_owned();
        }
    }
    view
}
