//! What the engine asks a provider to do.

use std::collections::HashMap;

use tether_types::{Message, Support};

/// How much reasoning a model should spend. The type lives in `tether-types`.
pub use tether_types::ReasoningEffort;

/// A tool the model may call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpec {
    /// Tool name, such as `edit_file`.
    pub name: String,
    /// What the tool does, written for the model.
    pub description: String,
    /// JSON Schema of the arguments, as a JSON object in text form.
    pub input_schema_json: String,
}

/// Bytes resolved by the engine for one image reference.
///
/// Providers never read the blob store. The engine resolves `MessagePart::ImageRef` values and
/// puts the bytes in [`ChatRequestOptions::image_data`] under the same blob hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    /// The image media type, such as `image/png`.
    pub mime_type: String,
    /// The original image bytes.
    pub bytes: Vec<u8>,
}

/// Settings for a provider-native web search tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebSearchOptions {
    /// Maximum number of searches the provider may run.
    pub max_uses: u32,
}

impl Default for WebSearchOptions {
    fn default() -> Self {
        Self { max_uses: 5 }
    }
}

/// Optional data and capabilities used to build one provider request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequestOptions {
    /// Resolved image bytes keyed by `MessagePart::ImageRef::blob_hash`.
    pub image_data: HashMap<String, ImageData>,
    /// Whether the selected catalog model accepts image input.
    pub supports_images: Support,
    /// Whether to add the provider-native web search tool.
    pub native_web_search: bool,
    /// Limits for the provider-native web search tool.
    pub web_search: WebSearchOptions,
}

impl Default for ChatRequestOptions {
    fn default() -> Self {
        Self {
            image_data: HashMap::new(),
            supports_images: Support::Unknown,
            native_web_search: false,
            web_search: WebSearchOptions::default(),
        }
    }
}

/// One request for a model response.
///
/// Order matters for prompt caching: `system` and `tools` come first, so an adapter can
/// mark them as the cached prefix, and `messages` follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    /// The provider's own model identifier.
    pub model_id: String,
    /// System prompt, instructions, and the memory slice, already joined.
    pub system: String,
    /// The conversation so far, oldest first.
    pub messages: Vec<Message>,
    /// Tools the model may call. Empty for a plain chat turn.
    pub tools: Vec<ToolSpec>,
    /// Upper bound on generated tokens.
    pub max_output_tokens: u32,
    /// Reasoning effort, or `None` for the model's default.
    pub reasoning: Option<ReasoningEffort>,
}
