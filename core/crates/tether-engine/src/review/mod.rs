//! One-shot second-model review execution.

use std::sync::Arc;

use tether_providers::{ChatProvider, ChatRequest, StreamEvent};
use tether_quality::{ParsedReview, QualityReport, ReviewInput, parse_review, review_prompt};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Maximum diff bytes sent to the review model.
pub const MAX_REVIEW_DIFF_BYTES: usize = 128 * 1024;

/// The parsed result of one review request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewResult {
    /// Summary and validated file-and-line findings.
    pub review: ParsedReview,
    /// Whether the submitted diff was shortened.
    pub truncated: bool,
}

/// Sends one review prompt without exposing tools to the reviewer.
///
/// # Errors
/// Returns an error when the provider fails or the response is not valid review JSON.
pub async fn run_review(
    provider: Arc<dyn ChatProvider>,
    model_id: &str,
    task: &str,
    diff: &str,
) -> Result<ReviewResult, String> {
    let (diff, truncated) = cap_diff(diff);
    let prompt = review_prompt(&ReviewInput {
        diff: &diff,
        task,
        report: &QualityReport::new(Vec::new()),
        max_diff_chars: MAX_REVIEW_DIFF_BYTES,
    });
    let request = ChatRequest {
        model_id: model_id.to_owned(),
        system: prompt.system,
        messages: vec![tether_types::Message {
            id: tether_types::MessageId::new("review-prompt"),
            session_id: tether_types::SessionId::new("review"),
            role: tether_types::Role::User,
            seq: 0,
            created_at_ms: 0,
            rewound: false,
            parts: vec![tether_types::MessagePart::Text { text: prompt.user }],
        }],
        tools: Vec::new(),
        max_output_tokens: 4_000,
        reasoning: None,
    };
    let (sender, mut receiver) = mpsc::channel(32);
    let cancel = CancellationToken::new();
    let task = tokio::spawn(async move { provider.stream_chat(&request, sender, cancel).await });
    let mut reply = String::new();
    while let Some(event) = receiver.recv().await {
        if let StreamEvent::TextDelta { text } = event {
            reply.push_str(&text);
        }
    }
    task.await
        .map_err(|_| "review model stopped".to_owned())?
        .map_err(|error| error.to_string())?;
    let review = parse_review(&reply, &diff).map_err(|error| error.to_string())?;
    Ok(ReviewResult { review, truncated })
}

fn cap_diff(diff: &str) -> (String, bool) {
    if diff.len() <= MAX_REVIEW_DIFF_BYTES {
        return (diff.to_owned(), false);
    }
    let marker = "\n[diff truncated by Tether]";
    let limit = MAX_REVIEW_DIFF_BYTES.saturating_sub(marker.len());
    let mut end = limit.min(diff.len());
    while end > 0 && !diff.is_char_boundary(end) {
        end -= 1;
    }
    (format!("{}{}", &diff[..end], marker), true)
}
