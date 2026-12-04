#![expect(
    clippy::excessive_nesting,
    reason = "attachment and message walks keep their filtering order visible"
)]

use std::fs;

use tether_providers::{ChatRequestOptions, ImageData};
use tether_types::{CoreError, MessagePart, Support};

use super::super::SessionActor;

impl SessionActor {
    pub(super) fn request_options(
        &self,
        messages: &[tether_types::Message],
    ) -> Result<ChatRequestOptions, CoreError> {
        let model = self
            .store
            .models(self.session.provider)
            .map_err(super::super::store_error)?
            .into_iter()
            .find(|model| model.id == self.session.model_id);
        let mut options = ChatRequestOptions {
            supports_images: model.map_or(Support::Unknown, |value| value.caps.images),
            native_web_search: self.session.web_search
                && crate::model_supports_native_web_search(
                    self.session.provider,
                    &self.session.model_id,
                ),
            ..ChatRequestOptions::default()
        };
        if options.supports_images == Support::No {
            return Ok(options);
        }
        let mut kept = 0usize;
        for message in messages.iter().rev() {
            for part in message.parts.iter().rev() {
                let MessagePart::ImageRef {
                    blob_hash,
                    media_type,
                } = part
                else {
                    continue;
                };
                if kept < 3 {
                    let bytes = self.read_attachment(blob_hash, media_type)?;
                    options.image_data.insert(
                        blob_hash.clone(),
                        ImageData {
                            mime_type: media_type.clone(),
                            bytes,
                        },
                    );
                    kept += 1;
                }
            }
        }
        Ok(options)
    }

    pub(super) fn prepare_messages(
        messages: &[tether_types::Message],
        image_support: Support,
    ) -> Vec<tether_types::Message> {
        let mut kept = 0usize;
        let mut prepared = messages.to_vec();
        for message in prepared.iter_mut().rev() {
            for part in message.parts.iter_mut().rev() {
                if !matches!(part, MessagePart::ImageRef { .. }) {
                    continue;
                }
                if image_support == Support::No {
                    *part = MessagePart::Text {
                        text: "[image omitted: this model cannot read images]".into(),
                    };
                } else if kept < 3 {
                    kept += 1;
                } else {
                    *part = MessagePart::Text {
                        text: "[image omitted to save context]".into(),
                    };
                }
            }
        }
        crate::tool_loop::fence_history(&mut prepared);
        prepared
    }

    fn read_attachment(&self, hash: &str, media_type: &str) -> Result<Vec<u8>, CoreError> {
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(CoreError::InvalidInput {
                message: "image attachment reference is invalid".into(),
            });
        }
        let root = self
            .attachments_root
            .as_deref()
            .ok_or_else(|| CoreError::Internal {
                message: "image attachment storage is unavailable".into(),
            })?;
        let extension =
            attachment_extension(media_type).ok_or_else(|| CoreError::InvalidInput {
                message: "image media type is unsupported".into(),
            })?;
        fs::read(
            root.join(self.session.id.as_str())
                .join(format!("{hash}.{extension}")),
        )
        .map_err(|_| CoreError::Internal {
            message: "image attachment is unavailable".into(),
        })
    }
}

#[cfg(test)]
#[path = "turn_attachments_tests.rs"]
mod turn_attachments_tests;

fn attachment_extension(media_type: &str) -> Option<&'static str> {
    match media_type {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpeg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        _ => None,
    }
}
