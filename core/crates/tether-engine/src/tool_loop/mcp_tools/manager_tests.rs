use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tether_mcp::McpTransport;
use tokio_util::sync::CancellationToken;

use super::tests::{ScriptedTransport, empty_reply, initialize, listing, server};
use super::*;

#[tokio::test]
async fn connects_lazily_and_expires_tool_list_cache() {
    let transport = ScriptedTransport::new(vec![
        initialize(),
        empty_reply(202),
        listing(2, "first"),
        listing(3, "second"),
    ]);
    let calls = Arc::new(AtomicU64::new(0));
    let factory_transport = Arc::clone(&transport);
    let factory_calls = Arc::clone(&calls);
    let factory: McpTransportFactory = Arc::new(move |_| {
        factory_calls.fetch_add(1, Ordering::Relaxed);
        Ok(factory_transport.clone() as Arc<dyn McpTransport>)
    });
    let now = Arc::new(AtomicU64::new(0));
    let clock_now = Arc::clone(&now);
    let manager = McpManager::with_factory_and_clock(
        vec![server()],
        factory,
        Arc::new(move || clock_now.load(Ordering::Relaxed)),
    );
    let cancel = CancellationToken::new();

    assert_eq!(manager.status("server-1"), Some(McpServerStatus::NotTried));
    assert_eq!(
        manager.tools("server-1", &cancel).await.unwrap().tools[0].name,
        "first"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    now.store(5 * 60 * 1_000, Ordering::Relaxed);
    assert_eq!(
        manager.tools("server-1", &cancel).await.unwrap().tools[0].name,
        "second"
    );
}

#[tokio::test]
async fn failed_connection_is_recorded_and_disabling_closes_a_session() {
    let factory: McpTransportFactory = Arc::new(|_| Err("connection failed".into()));
    let manager = McpManager::with_transport_factory(vec![server()], factory);
    let error = manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap_err();
    assert_eq!(error, "connection failed");
    assert_eq!(
        manager.status("server-1"),
        Some(McpServerStatus::Failed("connection failed".into()))
    );

    let transport = ScriptedTransport::new(vec![
        initialize(),
        empty_reply(202),
        listing(2, "read"),
        empty_reply(202),
    ]);
    let manager = McpManager::with_transport_factory(
        vec![server()],
        Arc::new({
            let transport = Arc::clone(&transport);
            move |_| Ok(transport.clone() as Arc<dyn McpTransport>)
        }),
    );
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    manager.set_enabled("server-1", false).await.unwrap();
    assert_eq!(transport.deletes.lock().unwrap().len(), 1);
    assert_eq!(manager.status("server-1"), Some(McpServerStatus::Disabled));
}
