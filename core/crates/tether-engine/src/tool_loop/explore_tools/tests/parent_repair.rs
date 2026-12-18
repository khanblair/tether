use std::sync::Arc;

use tether_providers::{ChatProvider, ChatRequest};
use tether_types::{CoreError, MessagePart};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::super::super::ToolLoop;
use super::support::*;

fn parent_request(messages: Vec<tether_types::Message>) -> ChatRequest {
    ChatRequest {
        model_id: "explore-model".into(),
        system: "parent".into(),
        messages,
        tools: Vec::new(),
        max_output_tokens: 100,
        reasoning: None,
    }
}

fn assert_parent_calls_are_answered(fixture: &Fixture) {
    let messages = fixture.store.messages(&fixture.session).unwrap();
    let calls = messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::ToolCall { id, .. } => Some(id),
            _ => None,
        })
        .collect::<Vec<_>>();
    let results = messages
        .iter()
        .flat_map(|message| message.parts.iter())
        .filter_map(|part| match part {
            MessagePart::ToolResult { tool_call_id, .. } => Some(tool_call_id),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(calls.iter().all(|call| results.contains(call)));
}

async fn run_following_turn(
    fixture: &mut Fixture,
    runner: &ToolLoop,
    provider: Arc<dyn ChatProvider>,
) {
    let request = parent_request(fixture.store.context_messages(&fixture.session).unwrap());
    let mut context = context(fixture, CancellationToken::new());
    runner.run(provider, request, &mut context).await.unwrap();
}

#[tokio::test]
async fn failed_nested_explore_repairs_its_parent_call_for_the_next_turn() {
    let mut fixture = fixture();
    let provider = Arc::new(Script::failing_nested());
    let runner = ToolLoop::new(PathGuard::new(fixture.root.path()).unwrap());
    let request = parent_request(Vec::new());
    let mut context = context(&mut fixture, CancellationToken::new());

    let result = runner.run(provider.clone(), request, &mut context).await;

    assert!(matches!(result, Err(CoreError::Network { .. })));
    assert_parent_calls_are_answered(&fixture);
    run_following_turn(&mut fixture, &runner, provider).await;
}

#[tokio::test]
async fn cancelled_nested_explore_repairs_its_parent_call_for_the_next_turn() {
    let mut fixture = fixture();
    let started = Arc::new(tokio::sync::Notify::new());
    let provider = Arc::new(Script::delayed_nested(Arc::clone(&started)));
    let runner = ToolLoop::new(PathGuard::new(fixture.root.path()).unwrap());
    let cancel = CancellationToken::new();
    let request = parent_request(Vec::new());
    let result = {
        let mut context = context(&mut fixture, cancel.clone());
        let future = runner.run(provider.clone(), request, &mut context);
        tokio::pin!(future);
        tokio::select! {
            result = &mut future => result,
            () = started.notified() => {
                cancel.cancel();
                future.await
            }
        }
    };

    assert!(matches!(result, Err(CoreError::Cancelled { .. })));
    assert_parent_calls_are_answered(&fixture);
    run_following_turn(&mut fixture, &runner, provider).await;
}
