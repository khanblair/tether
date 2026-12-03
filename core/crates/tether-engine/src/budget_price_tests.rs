//! Tests that a money budget pauses a turn when the model's price is unknown.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::{BudgetSettings, Store};
use tether_types::{CoreEvent, ModelCaps, ModelInfo, ModelPrice, PriceSource, Provider, SessionId};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::SessionActor;
use crate::session_tests::{Recorder, next_event, seeded_store};

/// Counts requests and finishes each one without usage.
struct CountingProvider(Arc<AtomicUsize>);

impl ChatProvider for CountingProvider {
    fn stream_chat<'a>(
        &'a self,
        _request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            self.0.fetch_add(1, Ordering::SeqCst);
            events
                .send(StreamEvent::Finished {
                    stop_reason: StopReason::EndTurn,
                })
                .await
                .unwrap();
            Ok(())
        })
    }
}

fn set_daily_budget(path: &std::path::Path, daily: Option<u64>) {
    Store::open(path)
        .unwrap()
        .set_budgets(
            BudgetSettings {
                daily_limit_micros: daily,
                session_limit_micros: None,
            },
            1,
        )
        .unwrap();
}

fn seed_known_price(path: &std::path::Path) {
    Store::open(path)
        .unwrap()
        .replace_models(
            Provider::Anthropic,
            &[ModelInfo {
                provider: Provider::Anthropic,
                id: "test-model".into(),
                display_name: "Test".into(),
                context_window: None,
                max_output_tokens: None,
                price: Some(ModelPrice {
                    input_micros: 1,
                    output_micros: 1,
                    cache_read_micros: None,
                    cache_write_micros: None,
                    source: PriceSource::Provider,
                }),
                caps: ModelCaps::UNKNOWN,
            }],
            1,
        )
        .unwrap();
}

/// Starts an actor on a seeded store and returns its handle, event feed, and call counter.
fn start(
    store: Store,
    id: &SessionId,
) -> (
    crate::SessionHandle,
    mpsc::UnboundedReceiver<CoreEvent>,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::unbounded_channel();
    let (actor, handle) = SessionActor::new(
        store,
        id,
        Arc::new(CountingProvider(Arc::clone(&calls))),
        Arc::new(Recorder(tx)),
    )
    .unwrap();
    let task = tokio::spawn(actor.run());
    (handle, rx, calls, task)
}

/// Reads events until the turn finishes, failing on any budget-price pause.
async fn finish_turn_without_price_pause(rx: &mut mpsc::UnboundedReceiver<CoreEvent>) {
    loop {
        let event = next_event(rx).await;
        if matches!(event, CoreEvent::TurnFinished { .. }) {
            return;
        }
        assert!(
            !matches!(event, CoreEvent::BudgetPriceUnknown { .. }),
            "unexpected price pause"
        );
    }
}

/// Reads events until the gate pauses for an unknown price.
async fn wait_for_price_pause(rx: &mut mpsc::UnboundedReceiver<CoreEvent>) {
    loop {
        let event = next_event(rx).await;
        assert!(
            !matches!(event, CoreEvent::TurnFinished { .. }),
            "turn ran without a price pause"
        );
        if matches!(event, CoreEvent::BudgetPriceUnknown { .. }) {
            return;
        }
    }
}

#[tokio::test]
async fn unknown_price_with_a_budget_pauses_before_the_request_until_continued() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (store, id) = seeded_store(&path);
    set_daily_budget(&path, Some(10_000));
    let (handle, mut rx, calls, task) = start(store, &id);

    handle.send_message("first".into()).await.unwrap();
    wait_for_price_pause(&mut rx).await;
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    handle.continue_past_budget();
    finish_turn_without_price_pause(&mut rx).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    handle.send_message("second".into()).await.unwrap();
    finish_turn_without_price_pause(&mut rx).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn unknown_price_without_a_budget_runs_normally() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (store, id) = seeded_store(&path);
    let (handle, mut rx, calls, task) = start(store, &id);

    handle.send_message("task".into()).await.unwrap();
    finish_turn_without_price_pause(&mut rx).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    drop(handle);
    task.await.unwrap();
}

#[tokio::test]
async fn known_price_with_a_budget_runs_normally() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.db");
    let (store, id) = seeded_store(&path);
    seed_known_price(&path);
    set_daily_budget(&path, Some(10_000));
    let (handle, mut rx, calls, task) = start(store, &id);

    handle.send_message("task".into()).await.unwrap();
    finish_turn_without_price_pause(&mut rx).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    drop(handle);
    task.await.unwrap();
}
