//! The one provider factory used by a saved session.

use std::sync::Arc;

use tether_providers::{
    AnthropicConfig, AnthropicProvider, ChatProvider, DeepSeekConfig, DeepSeekProvider,
    GeminiConfig, GeminiProvider, OpenAiConfig, OpenAiProvider, OpenRouterConfig,
    OpenRouterProvider, ProviderClient, ProviderError, http_client,
};
use tether_types::Provider;

/// Reports whether the selected provider exposes its native web-search option.
#[must_use]
pub fn model_supports_native_web_search(provider: Provider, model: &str) -> bool {
    let Ok(client) = http_client() else {
        return false;
    };
    match provider {
        Provider::Anthropic => AnthropicProvider::new(client, AnthropicConfig::new(""))
            .supports_native_web_search(model),
        Provider::OpenAi => {
            OpenAiProvider::new(client, OpenAiConfig::new("")).supports_native_web_search(model)
        }
        Provider::Gemini => {
            GeminiProvider::new(client, GeminiConfig::new("")).supports_native_web_search(model)
        }
        Provider::DeepSeek => DeepSeekProvider::new(client, DeepSeekConfig::deepseek(""))
            .supports_native_web_search(model),
        Provider::OpenRouter => OpenRouterProvider::new(client, OpenRouterConfig::openrouter(""))
            .supports_native_web_search(model),
    }
}

/// Builds the selected provider without exposing its key to Kotlin.
///
/// # Errors
/// Returns an error when the shared HTTPS client cannot start.
pub fn provider_for(provider: Provider, key: &str) -> Result<Arc<dyn ChatProvider>, ProviderError> {
    let client = http_client()?;
    Ok(match provider {
        Provider::Anthropic => Arc::new(AnthropicProvider::new(client, AnthropicConfig::new(key))),
        Provider::OpenAi => Arc::new(OpenAiProvider::new(client, OpenAiConfig::new(key))),
        Provider::Gemini => Arc::new(GeminiProvider::new(client, GeminiConfig::new(key))),
        Provider::DeepSeek => {
            Arc::new(DeepSeekProvider::new(client, DeepSeekConfig::deepseek(key)))
        }
        Provider::OpenRouter => Arc::new(OpenRouterProvider::new(
            client,
            OpenRouterConfig::openrouter(key),
        )),
    })
}
