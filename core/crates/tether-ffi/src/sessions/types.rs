//! Public error and input types for the session runtime.

/// A session could not be created, opened, or updated.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum SessionRuntimeError {
    /// The requested session does not exist.
    #[error("session not found")]
    NotFound,
    /// The selected provider has no saved key.
    #[error("provider key is not saved")]
    MissingKey,
    /// The model id, message, or title is empty.
    #[error("input must have text")]
    EmptyInput,
    /// The session is in the middle of a turn or approval.
    #[error("session is busy")]
    Busy,
    /// A checkpoint snapshot failed its hash or size check.
    #[error("checkpoint snapshot is corrupt")]
    CorruptSnapshot,
    /// Retention removed the blob needed for a file rewind.
    #[error("checkpoint snapshot is unavailable")]
    CheckpointUnavailable,
    /// A checkpoint path failed the workspace guard.
    #[error("checkpoint path is invalid")]
    InvalidPath,
    /// The session store or provider is unavailable.
    #[error("session is unavailable")]
    Unavailable,
    /// Bypass is only available after the app confirms it in memory.
    #[error("bypass needs confirmation")]
    BypassNeedsConfirmation,
    /// Global instructions exceed the 32 KiB cap.
    #[error("global instructions exceed their character cap")]
    InstructionsTooLong,
    /// Plan execution needs a working mode other than Plan or Bypass.
    #[error("working mode must not be Plan or Bypass")]
    InvalidWorkingMode,
    /// The message contains more than four images.
    #[error("at most four images may be attached")]
    TooManyImages,
    /// The selected model does not accept image input.
    #[error("this model does not support images")]
    ImagesNotSupported,
    /// The image media type is not supported.
    #[error("unsupported image type")]
    UnsupportedImageType,
    /// An image is larger than the selected provider allows.
    #[error("image is too large; limit is {limit_bytes} bytes")]
    ImageTooLarge { limit_bytes: u64 },
    /// The attachment could not be written or read.
    #[error("image attachment is unavailable")]
    AttachmentUnavailable,
    /// The session is a project session, so it cannot be moved into a project.
    #[error("session is not a chat")]
    NotAChat,
    /// The chat is archived, so it cannot be moved until it is restored.
    #[error("session is archived")]
    SessionArchived,
    /// The target project is archived to a file and cannot receive a chat.
    #[error("project is archived")]
    ProjectArchived,
}

/// Image bytes supplied for one user turn.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ImageInput {
    /// MIME type, one of png, jpeg, webp, or gif.
    pub mime: String,
    /// Complete encoded image bytes.
    pub bytes: Vec<u8>,
}
