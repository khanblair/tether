use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio_util::sync::CancellationToken;

use crate::era_cache::{contains_url, insert_url, key_for_url, len};

use crate::modern_tests::{DiscoverReply, InitializeReply, ModernMock, config_with_url, methods};
use crate::{McpError, McpSession};

static URL_ID: AtomicUsize = AtomicUsize::new(1);

fn unique_url() -> String {
    let id = URL_ID.fetch_add(1, Ordering::Relaxed);
    format!("https://cache.example.test/mcp/{id}")
}

#[tokio::test]
async fn a_modern_connect_is_cached_for_the_next_connect() {
    let url = unique_url();
    let first_mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(
        config_with_url(&url),
        first_mock.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    let second_mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(
        config_with_url(&url),
        second_mock.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    assert_eq!(methods(&first_mock), vec!["initialize"]);
    assert_eq!(methods(&second_mock), Vec::<String>::new());
}

#[tokio::test]
async fn the_cache_key_drops_query_and_keeps_no_secret_value() {
    let first_url = format!("{}?token=sk-test-aaaaaaaaaaaaaaaa", unique_url());
    let second_url = first_url.replace("token=sk-test-aaaaaaaaaaaaaaaa", "other=1");
    let first_mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(
        config_with_url(&first_url),
        first_mock,
        CancellationToken::new(),
    )
    .await
    .unwrap();

    let second_mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(
        config_with_url(&second_url),
        second_mock.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    assert_eq!(
        key_for_url("https://cache.example.test/mcp/${KEY}?token=secret#fragment"),
        "https://cache.example.test/mcp/${KEY}"
    );
    assert!(!key_for_url(&first_url).contains("sk-test-aaaaaaaaaaaaaaaa"));
    assert_eq!(methods(&second_mock), Vec::<String>::new());
}

#[tokio::test]
async fn a_legacy_connect_is_not_cached() {
    let url = unique_url();
    let mock = Arc::new(ModernMock::new(
        InitializeReply::Legacy,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(config_with_url(&url), mock, CancellationToken::new())
        .await
        .unwrap();

    assert!(!contains_url(&url));
}

#[tokio::test]
async fn a_cached_404_runs_the_full_flow_and_retries_once() {
    let url = unique_url();
    let seed = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(config_with_url(&url), seed, CancellationToken::new())
        .await
        .unwrap();

    let mock = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    mock.add_modern_status(404);
    let mut session = McpSession::connect(
        config_with_url(&url),
        mock.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    session.list_tools(&CancellationToken::new()).await.unwrap();

    assert_eq!(
        methods(&mock),
        vec!["tools/list", "initialize", "tools/list"]
    );
}

#[tokio::test]
async fn a_cached_server_that_went_back_to_the_old_form_leaves_the_cache() {
    let url = unique_url();
    let seed = Arc::new(ModernMock::new(
        InitializeReply::Fast,
        DiscoverReply::Failed(500),
    ));
    McpSession::connect(config_with_url(&url), seed, CancellationToken::new())
        .await
        .unwrap();
    assert!(contains_url(&url));

    let mock = Arc::new(ModernMock::new(
        InitializeReply::Legacy,
        DiscoverReply::Failed(500),
    ));
    mock.add_modern_status(404);
    let mut session = McpSession::connect(
        config_with_url(&url),
        mock.clone(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    // The mock answers only the modern form after the handshake, so the retry may fail.
    // What matters is that the full flow ran and the stale entry is gone.
    drop(session.list_tools(&CancellationToken::new()).await);

    assert!(methods(&mock).contains(&"initialize".to_owned()));
    assert!(!contains_url(&url));
}

#[tokio::test]
async fn non_probe_errors_keep_the_cache_and_do_not_probe() {
    for status in [401, 403, 429, 500] {
        let url = unique_url();
        let seed = Arc::new(ModernMock::new(
            InitializeReply::Fast,
            DiscoverReply::Failed(500),
        ));
        McpSession::connect(config_with_url(&url), seed, CancellationToken::new())
            .await
            .unwrap();

        let mock = Arc::new(ModernMock::new(
            InitializeReply::Fast,
            DiscoverReply::Failed(500),
        ));
        mock.add_modern_status(status);
        let mut session = McpSession::connect(
            config_with_url(&url),
            mock.clone(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let result = session.list_tools(&CancellationToken::new()).await;

        assert!(matches!(result, Err(McpError::Http { status: actual, .. }) if actual == status));
        assert!(contains_url(&url));
        assert_eq!(methods(&mock), vec!["tools/list"]);
    }
}

#[test]
fn the_cache_holds_at_most_256_keys() {
    for _ in 0..256 {
        insert_url(&unique_url());
    }
    insert_url(&unique_url());

    // Other tests share the cache and may remove a key, so only the upper bound is exact.
    assert!(len() <= 256);
}
