use std::path::Path;
use std::sync::Arc;

use super::update_tests::{PlainPlatform, add_http, factory, runtime};
use crate::mcp_add::FfiMcpAdder;
use crate::mcp_staged_env::StagedMcpEnv;
use crate::mcp_types::{McpHeaderInput, McpRuntimeError};
use tether_engine::{McpServerStatus, McpTransportFactory, McpUpdateRequest};
use tether_mcp::{BodyStream, HttpDelete, HttpPost, HttpReply, McpTransport};
use tether_store::Store;
use tether_types::ToolCallId;
use tokio_util::sync::CancellationToken;

#[test]
fn http_401_and_403_map_to_unauthorized() {
    for status in [401, 403] {
        let dir = tempfile::tempdir().unwrap();
        let runtime = runtime(dir.path(), Arc::new(PlainPlatform), factory(status));
        let id = add_http(&runtime, "docs");

        assert!(matches!(
            runtime.test_mcp_server(&id, String::new()),
            Err(McpRuntimeError::Unauthorized)
        ));
    }
}

#[test]
fn ffi_adder_keeps_add_and_update_enabled_when_challenge_needs_sign_in() {
    let fixture = challenge_fixture();
    assert_add_needs_sign_in(&fixture);
    assert_saved_header_disables(&fixture);
    assert_update_needs_sign_in(&fixture);
}

struct ChallengeFixture {
    _dir: tempfile::TempDir,
    runtime: Arc<crate::mcp::McpRuntime>,
    adder: FfiMcpAdder,
    id: String,
}

fn challenge_fixture() -> ChallengeFixture {
    let dir = tempfile::tempdir().unwrap();
    let runtime = runtime(dir.path(), Arc::new(PlainPlatform), challenge_factory());
    let id = add_http(&runtime, "docs");
    let adder = FfiMcpAdder::new(
        Path::new(&runtime.database_path),
        Arc::clone(&runtime.vault),
        Arc::clone(&runtime.manager),
        Arc::new(StagedMcpEnv::new()),
        Arc::new(|| true),
    );
    ChallengeFixture {
        _dir: dir,
        runtime,
        adder,
        id,
    }
}

fn assert_add_needs_sign_in(fixture: &ChallengeFixture) {
    let server = Store::open(Path::new(&fixture.runtime.database_path))
        .unwrap()
        .load_mcp_server(&fixture.id)
        .unwrap()
        .unwrap();
    let outcome = fixture
        .runtime
        .runtime
        .block_on(
            fixture
                .adder
                .test_and_finish(server, Vec::new(), CancellationToken::new()),
        );
    assert!(matches!(
        outcome.unwrap().test,
        tether_engine::McpTestOutcome::NeedsSignIn
    ));
    assert!(
        Store::open(Path::new(&fixture.runtime.database_path))
            .unwrap()
            .load_mcp_server(&fixture.id)
            .unwrap()
            .unwrap()
            .enabled
    );
    assert_eq!(
        fixture.runtime.manager.status(&fixture.id),
        Some(McpServerStatus::NeedsSignIn)
    );
}

fn assert_saved_header_disables(fixture: &ChallengeFixture) {
    let id = fixture
        .runtime
        .add_mcp_server(
            "keyed",
            "https://example.test/mcp",
            vec![McpHeaderInput {
                name: "Authorization".into(),
                value: "Bearer fake-key".into(),
            }],
            Vec::new(),
        )
        .unwrap();
    let server = Store::open(Path::new(&fixture.runtime.database_path))
        .unwrap()
        .load_mcp_server(&id)
        .unwrap()
        .unwrap();
    let outcome = fixture
        .runtime
        .runtime
        .block_on(
            fixture
                .adder
                .test_and_finish(server, Vec::new(), CancellationToken::new()),
        );
    assert!(matches!(
        outcome.unwrap().test,
        tether_engine::McpTestOutcome::Failed(reason)
            if reason == "The server refused the credentials. Check the key."
    ));
    assert!(
        !Store::open(Path::new(&fixture.runtime.database_path))
            .unwrap()
            .load_mcp_server(&id)
            .unwrap()
            .unwrap()
            .enabled
    );
}

fn assert_update_needs_sign_in(fixture: &ChallengeFixture) {
    let outcome = fixture
        .runtime
        .runtime
        .block_on(crate::mcp_add_update::update(
            &fixture.adder,
            McpUpdateRequest {
                name: "docs".into(),
                approved_address: Some("https://example.test/mcp".into()),
                rename_to: Some("manuals".into()),
                url: None,
                command: None,
                args: None,
                secret_headers: None,
                env_names: None,
            },
            &ToolCallId::new("fake-call"),
            CancellationToken::new(),
        ));
    assert!(matches!(
        outcome.unwrap().test,
        tether_engine::McpTestOutcome::NeedsSignIn
    ));
}

struct ChallengeTransport;

impl McpTransport for ChallengeTransport {
    fn post(&self, _request: HttpPost) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(challenge_reply()) })
    }

    fn delete(&self, _request: HttpDelete) -> tether_mcp::TransportFuture {
        Box::pin(async { Ok(empty_reply(200)) })
    }
}

fn challenge_factory() -> McpTransportFactory {
    Arc::new(|_| Ok(Arc::new(ChallengeTransport) as Arc<dyn McpTransport>))
}

fn challenge_reply() -> HttpReply {
    HttpReply {
        status: 401,
        headers: vec![(
            "WWW-Authenticate".into(),
            "Bearer resource_metadata=\"https://auth.example.test/meta\"".into(),
        )],
        body: BodyStream::from_chunks(Vec::new()),
    }
}

fn empty_reply(status: u16) -> HttpReply {
    HttpReply {
        status,
        headers: Vec::new(),
        body: BodyStream::from_chunks(Vec::new()),
    }
}
