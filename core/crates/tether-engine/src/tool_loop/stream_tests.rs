use std::sync::Arc;

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ChatRequestOptions, ProviderError, StopReason,
    StreamEvent,
};
use tether_store::{BlobStore, Store};
use tether_types::{CoreError, SessionId, ToolCallId};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::ToolLoopContext;
use super::stream::Response;

struct FragmentedCall {
    arguments: String,
}

impl ChatProvider for FragmentedCall {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            let id = ToolCallId::new("call");
            send(
                &events,
                StreamEvent::ToolCallStarted {
                    id: id.clone(),
                    name: "artifact_create".into(),
                },
            )
            .await?;
            send_fragments(&events, &id, &self.arguments).await?;
            send(&events, StreamEvent::ToolCallFinished { id }).await?;
            send(
                &events,
                StreamEvent::Finished {
                    stop_reason: StopReason::ToolUse,
                },
            )
            .await
        })
    }
}

async fn send(events: &mpsc::Sender<StreamEvent>, event: StreamEvent) -> Result<(), ProviderError> {
    events
        .send(event)
        .await
        .map_err(|_| ProviderError::Cancelled)
}

async fn send_fragments(
    events: &mpsc::Sender<StreamEvent>,
    id: &ToolCallId,
    arguments: &str,
) -> Result<(), ProviderError> {
    for fragment in arguments.as_bytes().chunks(1024) {
        send(
            events,
            StreamEvent::ToolCallArgsDelta {
                id: id.clone(),
                json_fragment: String::from_utf8(fragment.to_vec()).unwrap(),
            },
        )
        .await?;
    }
    Ok(())
}

async fn collect(arguments: String) -> Result<Response, CoreError> {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("store.db");
    let mut store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let session_id = SessionId::new("session");
    let approve = |_: &str, _: &str| true;
    let mut context = ToolLoopContext {
        session_id: &session_id,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: &approve,
        mode: &super::ask_mode,
        sink: None,
    };
    let request = ChatRequest {
        model_id: "fixture".into(),
        system: String::new(),
        messages: Vec::new(),
        tools: Vec::new(),
        max_output_tokens: 100,
        reasoning: None,
    };

    super::stream::response(
        Arc::new(FragmentedCall { arguments }),
        request,
        &mut context,
        &ChatRequestOptions::default(),
        None,
    )
    .await
}

fn arguments_with_content(content_bytes: usize) -> String {
    serde_json::json!({"content": "x".repeat(content_bytes)}).to_string()
}

#[tokio::test]
async fn collects_a_100_kib_tool_call_in_fragments() {
    let arguments = arguments_with_content(100 * 1024);

    let response = collect(arguments.clone()).await.unwrap();

    assert_eq!(response.calls.len(), 1);
    assert_eq!(response.calls[0].args, arguments);
}

#[tokio::test]
async fn refuses_tool_arguments_over_256_kib() {
    let arguments = arguments_with_content(256 * 1024);

    let Err(error) = collect(arguments).await else {
        panic!("oversized tool arguments were accepted");
    };

    assert_eq!(
        error,
        CoreError::InvalidInput {
            message: "tool arguments exceed the limit".into(),
        }
    );
}
