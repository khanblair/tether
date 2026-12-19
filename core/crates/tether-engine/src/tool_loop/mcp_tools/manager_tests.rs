use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tether_mcp::McpTransport;
use tether_mcp::Secret;
use tokio_util::sync::CancellationToken;

use super::tests::{
    ScriptedTransport, empty_reply, initialize, listing, manager_with_settings, server,
    stdio_definition, stdio_manager,
};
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

#[tokio::test]
async fn stdio_tool_setting_upsert_keeps_live_state() {
    let mut definition = stdio_definition("node");
    definition.tool_settings = vec![McpToolSetting {
        tool_name: "echo".into(),
        enabled: true,
        approval: McpApproval::Ask,
    }];
    let (manager, starts) = stdio_manager(definition);
    manager
        .refresh("stdio-1", &CancellationToken::new())
        .await
        .unwrap();
    let mut updated = stdio_definition("node");
    updated.tool_settings = vec![McpToolSetting {
        tool_name: "echo".into(),
        enabled: false,
        approval: McpApproval::Auto,
    }];

    manager.upsert(updated).await.unwrap();

    assert_eq!(manager.cached_tools("stdio-1").len(), 1);
    assert_eq!(manager.status("stdio-1"), Some(McpServerStatus::Connected));
    assert_eq!(starts.load(Ordering::Relaxed), 1);
    let slot = manager.slot("stdio-1").unwrap();
    let state = slot.lock().await;
    assert!(state.session.is_some());
    assert!(state.cached_at.is_some());
}

#[tokio::test]
async fn stdio_command_change_clears_live_state() {
    let (manager, _) = ready_stdio_manager().await;
    let changed = stdio_definition("python");

    manager.upsert(changed).await.unwrap();

    assert_stdio_state_reset(&manager).await;
}

#[tokio::test]
async fn stdio_environment_change_clears_live_state() {
    let (manager, _) = ready_stdio_manager().await;
    let mut changed = stdio_definition("node");
    changed.stdio.as_mut().unwrap().env[0].1 = Secret::from_text("changed");

    manager.upsert(changed).await.unwrap();

    assert_stdio_state_reset(&manager).await;
}

#[tokio::test]
async fn enabled_change_clears_live_state() {
    let (manager, _) = ready_stdio_manager().await;
    let mut changed = stdio_definition("node");
    changed.enabled = false;

    manager.upsert(changed).await.unwrap();

    assert_eq!(manager.cached_tools("stdio-1"), Vec::new());
    assert_eq!(manager.status("stdio-1"), Some(McpServerStatus::Disabled));
}

#[tokio::test]
async fn http_tool_setting_upsert_keeps_live_state() {
    let manager = manager_with_settings(vec![McpToolSetting {
        tool_name: "read".into(),
        enabled: true,
        approval: McpApproval::Ask,
    }]);
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    let mut updated = server();
    updated.tool_settings = vec![McpToolSetting {
        tool_name: "read".into(),
        enabled: false,
        approval: McpApproval::Auto,
    }];

    manager.upsert(updated).await.unwrap();

    assert_eq!(manager.cached_tools("server-1").len(), 1);
    assert_eq!(manager.status("server-1"), Some(McpServerStatus::Connected));
    let slot = manager.slot("server-1").unwrap();
    let state = slot.lock().await;
    assert!(state.session.is_some());
    assert!(state.cached_at.is_some());
}

#[tokio::test]
async fn http_header_change_clears_live_state() {
    let manager = manager_with_settings(Vec::new());
    manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    let mut changed = server();
    changed.headers = vec![("Authorization".into(), Secret::from_text("changed"))];

    manager.upsert(changed).await.unwrap();

    assert_eq!(manager.cached_tools("server-1"), Vec::new());
    assert_eq!(manager.status("server-1"), Some(McpServerStatus::NotTried));
}

#[tokio::test]
async fn stdio_server_lists_calls_and_restarts_once_after_exit() {
    let (manager, starts) = stdio_manager(stdio_definition("node"));
    let cancel = CancellationToken::new();
    assert_eq!(
        manager.tools("stdio-1", &cancel).await.unwrap().tools[0].name,
        "echo"
    );
    assert!(
        manager
            .call("stdio-1", "echo", "{}", &cancel)
            .await
            .is_err()
    );
    assert_eq!(
        manager
            .call("stdio-1", "echo", "{}", &cancel)
            .await
            .unwrap()
            .text,
        "restarted"
    );
    assert_eq!(starts.load(Ordering::Relaxed), 2);
    assert_eq!(
        manager.approval_target("stdio-1").unwrap().unwrap(),
        "TOKEN=<secret> node server.js (workspace: /project)"
    );
}

async fn ready_stdio_manager() -> (Arc<McpManager>, Arc<AtomicU64>) {
    let (manager, starts) = stdio_manager(stdio_definition("node"));
    manager
        .refresh("stdio-1", &CancellationToken::new())
        .await
        .unwrap();
    (manager, starts)
}

async fn assert_stdio_state_reset(manager: &McpManager) {
    assert_eq!(manager.cached_tools("stdio-1"), Vec::new());
    assert_eq!(manager.status("stdio-1"), Some(McpServerStatus::NotTried));
    let slot = manager.slot("stdio-1").unwrap();
    let state = slot.lock().await;
    assert!(state.session.is_none());
    assert!(state.cached_at.is_none());
}

#[tokio::test]
async fn upsert_installs_the_new_definition_when_closing_the_old_session_fails() {
    let transport =
        ScriptedTransport::new(vec![initialize(), empty_reply(202), listing(2, "read")]);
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
    let mut changed = server();
    changed.url = "https://new.example.test/mcp".into();

    manager.upsert(changed).await.unwrap();

    assert_eq!(manager.status("server-1"), Some(McpServerStatus::NotTried));
    assert_eq!(manager.cached_tools("server-1"), Vec::new());
}
