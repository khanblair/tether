use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tether_mcp::{McpTransport, Secret};
use tokio_util::sync::CancellationToken;

use super::tests::{ScriptedTransport, empty_reply, initialize, listing, server};
use super::*;

fn missing_server() -> McpServerDefinition {
    McpServerDefinition {
        secrets_missing: true,
        ..server()
    }
}

fn other_server() -> McpServerDefinition {
    McpServerDefinition {
        id: "server-2".into(),
        name: "other".into(),
        ..server()
    }
}

#[tokio::test]
async fn missing_secrets_fail_without_network_and_do_not_block_another_server() {
    let calls = Arc::new(AtomicUsize::new(0));
    let transport =
        ScriptedTransport::new(vec![initialize(), empty_reply(202), listing(2, "read")]);
    let factory_transport = Arc::clone(&transport);
    let factory_calls = Arc::clone(&calls);
    let factory: McpTransportFactory = Arc::new(move |_| {
        factory_calls.fetch_add(1, Ordering::Relaxed);
        Ok(factory_transport.clone() as Arc<dyn McpTransport>)
    });
    let manager =
        McpManager::with_transport_factory(vec![missing_server(), other_server()], factory);

    let refresh = manager.refresh("server-1", &CancellationToken::new()).await;
    assert_eq!(
        refresh.unwrap_err(),
        "A saved key is missing. Edit the server and enter it again."
    );
    let test = manager.test("server-1", &CancellationToken::new()).await;
    assert_eq!(
        test.unwrap_err(),
        "A saved key is missing. Edit the server and enter it again."
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    let working = manager
        .refresh("server-2", &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(working.tools[0].name, "read");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn upsert_of_a_fixed_definition_clears_the_missing_secret_failure() {
    let transport =
        ScriptedTransport::new(vec![initialize(), empty_reply(202), listing(2, "read")]);
    let factory_transport = Arc::clone(&transport);
    let factory: McpTransportFactory =
        Arc::new(move |_| Ok(factory_transport.clone() as Arc<dyn McpTransport>));
    let manager = McpManager::with_transport_factory(vec![missing_server()], factory);
    assert!(
        manager
            .refresh("server-1", &CancellationToken::new())
            .await
            .is_err()
    );

    let fixed = McpServerDefinition {
        secrets_missing: false,
        headers: vec![("Authorization".into(), Secret::from_text("key"))],
        ..server()
    };
    manager.upsert(fixed).await.unwrap();

    let listing = manager
        .refresh("server-1", &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(listing.tools[0].name, "read");
}
