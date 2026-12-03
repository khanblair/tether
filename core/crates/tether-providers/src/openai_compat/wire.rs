//! Wire types for OpenAI-compatible streams and errors.

use serde::{Deserialize, Deserializer};

/// Reads a field where a missing value and an explicit `null` both mean the default.
/// `#[serde(default)]` alone handles only the missing case, and some servers send `null`.
fn nullable<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Deserialize)]
pub(super) struct Chunk {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) choices: Vec<Choice>,
    #[serde(default)]
    pub(super) usage: Option<Usage>,
    #[serde(default)]
    pub(super) error: Option<WireError>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Choice {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) delta: Delta,
    #[serde(default)]
    pub(super) finish_reason: Option<String>,
    #[serde(default)]
    pub(super) message: Option<Message>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Message {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) annotations: Vec<UrlCitation>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Delta {
    #[serde(default)]
    pub(super) content: Option<String>,
    #[serde(default)]
    pub(super) refusal: Option<String>,
    #[serde(default)]
    pub(super) reasoning_content: Option<String>,
    #[serde(default)]
    pub(super) reasoning: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) annotations: Vec<UrlCitation>,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) tool_calls: Vec<ToolCallDelta>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct ToolCallDelta {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) index: u64,
    #[serde(default)]
    pub(super) id: Option<String>,
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) function: FunctionDelta,
}

#[derive(Debug, Clone)]
pub(super) struct UrlCitation {
    pub(super) url: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct UrlCitationFields {
    url: Option<String>,
    title: Option<String>,
}

impl<'de> Deserialize<'de> for UrlCitation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        let citation = value.get("url_citation").unwrap_or(&value);
        let fields: UrlCitationFields =
            serde_json::from_value(citation.clone()).map_err(serde::de::Error::custom)?;
        Ok(Self {
            url: fields.url,
            title: fields.title,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct FunctionDelta {
    #[serde(default)]
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) arguments: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Usage {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) prompt_tokens: u64,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) completion_tokens: u64,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) prompt_tokens_details: TokenDetails,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) prompt_cache_hit_tokens: u64,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct TokenDetails {
    #[serde(default, deserialize_with = "nullable")]
    pub(super) cached_tokens: u64,
    #[serde(default, deserialize_with = "nullable")]
    pub(super) cache_write_tokens: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct ErrorBody {
    pub(super) error: WireError,
}

#[derive(Debug, Deserialize)]
pub(super) struct WireError {
    pub(super) message: String,
    #[serde(default)]
    pub(super) code: Option<ErrorCode>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum ErrorCode {
    Number(u16),
    Text(String),
}

impl ErrorCode {
    pub(super) fn number(&self) -> Option<u16> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Text(value) => value.parse().ok(),
        }
    }
}
