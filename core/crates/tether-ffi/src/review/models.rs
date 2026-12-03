//! Saved reviewer-model lookup and the provider name mapping it uses.

use super::{REVIEW_MODEL_KEY, ReviewModelView, ReviewRuntimeError};
use crate::ProviderView;
use rusqlite::Connection;
use tether_types::Provider;

pub(super) fn read_review_model(
    database_path: &str,
) -> Result<Option<ReviewModelView>, ReviewRuntimeError> {
    let connection =
        Connection::open(database_path).map_err(|_| ReviewRuntimeError::Unavailable)?;
    let value = connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [REVIEW_MODEL_KEY],
            |row| row.get::<_, String>(0),
        )
        .ok();
    let Some(value) = value else {
        return Ok(None);
    };
    let Some((provider, model_id)) = value.split_once('|') else {
        return Err(ReviewRuntimeError::Unavailable);
    };
    let provider = provider_view(provider).ok_or(ReviewRuntimeError::Unavailable)?;
    Ok(Some(ReviewModelView {
        provider,
        model_id: model_id.to_owned(),
    }))
}

pub(super) fn providers() -> [Provider; 5] {
    [
        Provider::Anthropic,
        Provider::OpenAi,
        Provider::Gemini,
        Provider::DeepSeek,
        Provider::OpenRouter,
    ]
}

pub(super) fn provider_name(provider: ProviderView) -> &'static str {
    match provider {
        ProviderView::Anthropic => "anthropic",
        ProviderView::OpenAi => "openai",
        ProviderView::Gemini => "gemini",
        ProviderView::DeepSeek => "deepseek",
        ProviderView::OpenRouter => "openrouter",
    }
}

fn provider_view(value: &str) -> Option<ProviderView> {
    match value {
        "anthropic" => Some(ProviderView::Anthropic),
        "openai" => Some(ProviderView::OpenAi),
        "gemini" => Some(ProviderView::Gemini),
        "deepseek" => Some(ProviderView::DeepSeek),
        "openrouter" => Some(ProviderView::OpenRouter),
        _ => None,
    }
}
