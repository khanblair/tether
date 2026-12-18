use std::sync::{Arc, Mutex};
use std::time::Duration;

use tether_store::{BudgetSettings, ResponseUsageRecord, Store};
use tether_types::{
    BudgetScope, CoreEvent, ModelCaps, ModelInfo, ModelPrice, PriceSource, Provider, UsageSnapshot,
};
use tokio_util::sync::CancellationToken;

use super::{BudgetGate, CheckTarget};
use crate::EventSink;
use crate::usage::utc_day_from_ms;

struct ContinueOnReach {
    gate: Arc<BudgetGate>,
    warnings: Mutex<Vec<BudgetScope>>,
    reaches: Mutex<Vec<BudgetScope>>,
}

impl EventSink for ContinueOnReach {
    fn on_event(&self, event: CoreEvent) {
        match event {
            CoreEvent::BudgetWarning { scope, .. } => self.warnings.lock().unwrap().push(scope),
            CoreEvent::BudgetReached { scope, .. } => {
                self.reaches.lock().unwrap().push(scope);
                self.gate.continue_past_budget();
            }
            _ => {}
        }
    }
}

fn seeded() -> (Store, tether_store::SessionRecord) {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Budget", 1).unwrap();
    let session = store
        .create_session(
            &project.id,
            &tether_types::ModelRef {
                provider: Provider::Anthropic,
                model_id: "budget-model".into(),
            },
            tether_types::PermissionMode::Ask,
            1,
        )
        .unwrap();
    store
        .set_budgets(
            BudgetSettings {
                daily_limit_micros: Some(10_000),
                session_limit_micros: None,
            },
            1,
        )
        .unwrap();
    store
        .replace_models(
            Provider::Anthropic,
            &[ModelInfo {
                provider: Provider::Anthropic,
                id: "budget-model".into(),
                display_name: "Budget".into(),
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
    (store, session)
}

fn add_cost(store: &mut Store, session: &tether_store::SessionRecord, day: &str, cost: u64) {
    store
        .record_response_usage(&ResponseUsageRecord {
            session_id: session.id.clone(),
            provider: session.provider,
            model_id: session.model_id.clone(),
            project_id: session.project_id.as_str().into(),
            day: day.into(),
            usage: UsageSnapshot {
                cost_micros: cost,
                ..UsageSnapshot::default()
            },
            price_known: true,
            now_ms: 1,
        })
        .unwrap();
}

async fn check(
    gate: &BudgetGate,
    store: &mut Store,
    session: &tether_store::SessionRecord,
    sink: &ContinueOnReach,
    now_ms: i64,
) {
    let cancel = CancellationToken::new();
    gate.check(
        store,
        CheckTarget {
            session,
            sink,
            cancel: &cancel,
        },
        now_ms,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn daily_anchor_and_warning_reset_at_utc_midnight() {
    let (mut store, session) = seeded();
    let gate = BudgetGate::new();
    let sink = ContinueOnReach {
        gate: Arc::clone(&gate),
        warnings: Mutex::new(Vec::new()),
        reaches: Mutex::new(Vec::new()),
    };
    let first_day = 0_i64;
    let second_day = 86_400_000_i64;

    add_cost(&mut store, &session, &utc_day_from_ms(first_day), 8_000);
    check(&gate, &mut store, &session, &sink, first_day).await;
    add_cost(&mut store, &session, &utc_day_from_ms(first_day), 2_000);
    check(&gate, &mut store, &session, &sink, first_day).await;

    add_cost(&mut store, &session, &utc_day_from_ms(second_day), 8_000);
    check(&gate, &mut store, &session, &sink, second_day).await;
    add_cost(&mut store, &session, &utc_day_from_ms(second_day), 2_000);
    check(&gate, &mut store, &session, &sink, second_day).await;

    assert_eq!(sink.warnings.lock().unwrap().len(), 2);
    assert_eq!(sink.reaches.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn continue_from_the_reached_event_callback_wakes_the_waiter() {
    let (mut store, session) = seeded();
    add_cost(&mut store, &session, &utc_day_from_ms(0), 10_000);
    let gate = BudgetGate::new();
    let sink = ContinueOnReach {
        gate: Arc::clone(&gate),
        warnings: Mutex::new(Vec::new()),
        reaches: Mutex::new(Vec::new()),
    };

    tokio::time::timeout(
        Duration::from_secs(1),
        check(&gate, &mut store, &session, &sink, 0),
    )
    .await
    .unwrap();
    assert_eq!(sink.reaches.lock().unwrap().len(), 1);
}
