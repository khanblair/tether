//! Turn-sending controls on a running session: send, clear, interrupt, and rewind.

use std::sync::atomic::Ordering;

use super::ux;
use super::{ImageInput, SessionRunner, SessionRuntimeError};
use crate::{RewindScopeView, SendOutcomeView};

#[uniffi::export]
impl SessionRunner {
    /// Queues a plain text turn. Events arrive through the runtime's sink.
    /// Call from a background thread.
    ///
    /// # Errors
    /// Returns an error for empty input or a stopped actor.
    pub fn send_message(&self, text: String) -> Result<(), SessionRuntimeError> {
        if !self.valid.load(Ordering::Acquire) {
            return Err(SessionRuntimeError::Unavailable);
        }
        self.runtime
            .block_on(self.handle.send_message(text))
            .map_err(|error| match error {
                tether_engine::SessionActorError::EmptyMessage => SessionRuntimeError::EmptyInput,
                _ => SessionRuntimeError::Unavailable,
            })
    }

    /// Queues a turn and returns resolved and skipped file mentions.
    ///
    /// # Errors
    /// Returns an error for empty input, a stopped actor, or unavailable storage.
    pub fn send_message_with_outcome(
        &self,
        text: String,
    ) -> Result<SendOutcomeView, SessionRuntimeError> {
        if !self.valid.load(Ordering::Acquire) {
            return Err(SessionRuntimeError::Unavailable);
        }
        self.runtime
            .block_on(self.handle.send_message_with_mentions(text))
            .map(Into::into)
            .map_err(|error| match error {
                tether_engine::SessionActorError::EmptyMessage => SessionRuntimeError::EmptyInput,
                _ => SessionRuntimeError::Unavailable,
            })
    }

    /// Queues a turn with up to four image attachments.
    ///
    /// # Errors
    /// Returns a typed validation error when an image is unsupported, too large, or unavailable.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "The FFI method takes owned image inputs from Kotlin"
    )]
    pub fn send_message_with_images(
        &self,
        text: String,
        images: Vec<ImageInput>,
    ) -> Result<(), SessionRuntimeError> {
        if !self.valid.load(Ordering::Acquire) {
            return Err(SessionRuntimeError::Unavailable);
        }
        let attachments = crate::attachments::stage(
            &self.attachments_root,
            self.session_id.as_str(),
            self.provider,
            self.image_support,
            &images,
        )?;
        self.runtime
            .block_on(self.handle.send_message_with_images(text, attachments))
            .map_err(|error| match error {
                tether_engine::SessionActorError::EmptyMessage => SessionRuntimeError::EmptyInput,
                _ => SessionRuntimeError::Unavailable,
            })
    }

    /// Clears future model context while preserving the transcript.
    ///
    /// # Errors
    /// Returns an error when the actor is stopped or storage is unavailable.
    pub fn clear_context(&self) -> Result<(), SessionRuntimeError> {
        if !self.valid.load(Ordering::Acquire) {
            return Err(SessionRuntimeError::Unavailable);
        }
        self.runtime
            .block_on(self.handle.clear_context())
            .map_err(|_| SessionRuntimeError::Unavailable)
    }

    /// Cancels the active turn. Saved text remains in the transcript.
    pub fn interrupt(&self) {
        self.handle.interrupt();
    }

    /// Stops a running turn and restores a saved checkpoint in actor order.
    /// Call from a background thread.
    ///
    /// # Errors
    /// Returns an error when the checkpoint is absent or restoration fails.
    pub fn rewind(
        &self,
        checkpoint_id: String,
        scope: RewindScopeView,
    ) -> Result<(), SessionRuntimeError> {
        if !self.valid.load(Ordering::Acquire) {
            return Err(SessionRuntimeError::Unavailable);
        }
        self.runtime
            .block_on(self.handle.rewind(checkpoint_id, scope.into()))
            .map_err(|error| ux::map_rewind_error(&error))
    }
}
