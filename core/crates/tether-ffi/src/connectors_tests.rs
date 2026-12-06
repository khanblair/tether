use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tether_connectors::{
    ChatConnector, ChatId, Connector, ConnectorError, ConnectorFuture, ConnectorInfo, Inbound,
    MessageRef, Outbound, PollBatch,
};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::{SecretVault, SecretsPlatform, SecretsPlatformFailure};

const TOKEN: &str = "123456:fake-token-for-test";
const DISCORD_TOKEN: &str = "123456.fake-part.fake-secret";
const TELEGRAM_TOKEN_REFERENCE: &str = "connector-telegram-token";
const DISCORD_TOKEN_REFERENCE: &str = "connector-discord-token";

struct TestPlatform;

impl SecretsPlatform for TestPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct FakeChat {
    check: Mutex<Result<ConnectorInfo, ConnectorError>>,
    batches: Mutex<VecDeque<Result<PollBatch, ConnectorError>>>,
    sends: Mutex<Vec<Outbound>>,
    edits: Mutex<Vec<(MessageRef, String)>>,
    calls: Mutex<Vec<&'static str>>,
    cursors: Mutex<Vec<Option<String>>>,
    send_error: Mutex<Option<ConnectorError>>,
    edit_error: Mutex<Option<ConnectorError>>,
    ack_error: Mutex<Option<ConnectorError>>,
    block_poll: AtomicBool,
    poll_started: AtomicBool,
}

impl FakeChat {
    fn new(check: Result<ConnectorInfo, ConnectorError>) -> Arc<Self> {
        Arc::new(Self {
            check: Mutex::new(check),
            batches: Mutex::new(VecDeque::new()),
            sends: Mutex::new(Vec::new()),
            edits: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            cursors: Mutex::new(Vec::new()),
            send_error: Mutex::new(None),
            edit_error: Mutex::new(None),
            ack_error: Mutex::new(None),
            block_poll: AtomicBool::new(false),
            poll_started: AtomicBool::new(false),
        })
    }

    fn push_batch(&self, batch: PollBatch) {
        self.batches.lock().unwrap().push_back(Ok(batch));
    }

    fn push_error(&self, error: ConnectorError) {
        self.batches.lock().unwrap().push_back(Err(error));
    }

    fn sends(&self) -> Vec<Outbound> {
        self.sends.lock().unwrap().clone()
    }

    fn cursors(&self) -> Vec<Option<String>> {
        self.cursors.lock().unwrap().clone()
    }

    fn edits(&self) -> Vec<(MessageRef, String)> {
        self.edits.lock().unwrap().clone()
    }

    fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().unwrap().clone()
    }

    fn fail_sends(&self) {
        *self.send_error.lock().unwrap() = Some(ConnectorError::Offline);
    }

    fn fail_acks(&self) {
        *self.ack_error.lock().unwrap() = Some(ConnectorError::Offline);
    }

    fn fail_edits(&self) {
        *self.edit_error.lock().unwrap() = Some(ConnectorError::Offline);
    }

    fn set_check(&self, check: Result<ConnectorInfo, ConnectorError>) {
        *self.check.lock().unwrap() = check;
    }
}

impl Connector for FakeChat {
    #[allow(clippy::unnecessary_literal_bound)]
    fn id(&self) -> &str {
        "telegram"
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The fake checks cancellation around its scripted result"
    )]
    fn check(
        &self,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<ConnectorInfo, ConnectorError>> {
        let result = self.check.lock().unwrap().clone();
        Box::pin(async move {
            if cancel.is_cancelled() {
                Err(ConnectorError::Cancelled)
            } else {
                result
            }
        })
    }
}

impl ChatConnector for FakeChat {
    #[expect(
        clippy::excessive_nesting,
        reason = "The fake checks cancellation around its scripted poll"
    )]
    fn poll(
        &self,
        cursor: Option<String>,
        _wait: Duration,
        cancel: CancellationToken,
    ) -> ConnectorFuture<'_, Result<PollBatch, ConnectorError>> {
        self.cursors.lock().unwrap().push(cursor);
        self.poll_started.store(true, Ordering::Release);
        if self.block_poll.load(Ordering::Acquire) {
            return Box::pin(async move {
                cancel.cancelled().await;
                Err(ConnectorError::Cancelled)
            });
        }
        let result = self.batches.lock().unwrap().pop_front().unwrap_or_else(|| {
            Ok(PollBatch {
                events: Vec::new(),
                cursor: None,
            })
        });
        Box::pin(async move {
            if cancel.is_cancelled() {
                Err(ConnectorError::Cancelled)
            } else {
                result
            }
        })
    }

    fn send(&self, message: Outbound) -> ConnectorFuture<'_, Result<MessageRef, ConnectorError>> {
        self.sends.lock().unwrap().push(message.clone());
        let error = self.send_error.lock().unwrap().clone();
        let id = format!("message-{}", self.sends.lock().unwrap().len());
        let result = error.map_or_else(
            || {
                Ok(MessageRef {
                    chat: message.chat,
                    id,
                })
            },
            Err,
        );
        Box::pin(std::future::ready(result))
    }

    fn edit(
        &self,
        target: &MessageRef,
        text: &str,
    ) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
        self.calls.lock().unwrap().push("edit");
        self.edits
            .lock()
            .unwrap()
            .push((target.clone(), text.into()));
        let result = self.edit_error.lock().unwrap().clone().map_or(Ok(()), Err);
        Box::pin(std::future::ready(result))
    }

    fn ack(&self, _action_id: &str) -> ConnectorFuture<'_, Result<(), ConnectorError>> {
        self.calls.lock().unwrap().push("ack");
        let result = self.ack_error.lock().unwrap().clone().map_or(Ok(()), Err);
        Box::pin(std::future::ready(result))
    }
}

fn runtime(fake: Arc<FakeChat>) -> (tempfile::TempDir, Arc<SecretVault>, Arc<ConnectorRuntime>) {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let database = dir.path().join("tether.db");
    let runtime = ConnectorRuntime::with_connector_for_test(
        &database.to_string_lossy(),
        Arc::clone(&vault),
        fake,
    )
    .unwrap();
    (dir, vault, runtime)
}

fn runtime_with_factory(
    dir: &tempfile::TempDir,
    vault: Arc<SecretVault>,
    factory: ConnectorFactory,
) -> Arc<ConnectorRuntime> {
    runtime_with_factory_kind(ConnectorKind::Telegram, dir, vault, factory)
}

fn runtime_with_factory_kind(
    kind: ConnectorKind,
    dir: &tempfile::TempDir,
    vault: Arc<SecretVault>,
    factory: ConnectorFactory,
) -> Arc<ConnectorRuntime> {
    ConnectorRuntime::with_factory_for_test(
        kind,
        &dir.path().join("tether.db").to_string_lossy(),
        vault,
        factory,
    )
    .unwrap()
}

fn runtime_for_kind(
    kind: ConnectorKind,
    database: &Path,
    vault: Arc<SecretVault>,
    fake: Arc<FakeChat>,
) -> Arc<ConnectorRuntime> {
    ConnectorRuntime::with_connector_for_test_kind(
        kind,
        &database.to_string_lossy(),
        vault,
        fake as Arc<dyn ChatConnector>,
    )
    .unwrap()
}

fn message(chat: &str, text: &str) -> Inbound {
    Inbound::Message {
        chat: ChatId(chat.into()),
        private: true,
        text: text.into(),
    }
}

fn pair(runtime: &ConnectorRuntime, fake: &FakeChat) -> String {
    let code = runtime.start_pairing().unwrap();
    pair_chat(runtime, fake, "chat-1", &code);
    code
}

fn pair_chat(runtime: &ConnectorRuntime, fake: &FakeChat, chat: &str, code: &str) {
    fake.push_batch(PollBatch {
        events: vec![message(chat, &format!("/pair {code}"))],
        cursor: Some("cursor-1".into()),
    });
    runtime.poll_once(0).unwrap();
}

fn pair_named(runtime: &ConnectorRuntime, fake: &FakeChat, chat: &str) {
    let code = runtime.start_pairing().unwrap();
    pair_chat(runtime, fake, chat, &code);
}

#[test]
fn a_bad_token_is_not_saved() {
    let fake = FakeChat::new(Err(ConnectorError::InvalidCredentials));
    let (_dir, vault, runtime) = runtime(fake);

    assert!(matches!(
        runtime.save_token("bad".into()),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
    assert!(!vault.has(TELEGRAM_TOKEN_REFERENCE).unwrap());
}

#[test]
fn a_good_token_is_saved_under_the_connector_reference() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, vault, runtime) = runtime(fake);

    let info = runtime.save_token(format!(" {TOKEN} ")).unwrap();

    assert_eq!(info.name, "@test_bot");
    assert_eq!(
        vault.reveal(TELEGRAM_TOKEN_REFERENCE).unwrap().as_deref(),
        Some(TOKEN)
    );
}

#[test]
fn a_failed_replacement_keeps_the_old_token_and_connector() {
    let fake_a = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@bot_a".into(),
    }));
    let fake_b = FakeChat::new(Err(ConnectorError::InvalidCredentials));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let factory_a = Arc::clone(&fake_a);
    let factory_b = Arc::clone(&fake_b);
    let factory: ConnectorFactory = Arc::new(move |token| match token {
        "token-a" => Ok(Arc::clone(&factory_a) as Arc<dyn ChatConnector>),
        "token-b" => Ok(Arc::clone(&factory_b) as Arc<dyn ChatConnector>),
        _ => Err(ConnectorError::InvalidCredentials),
    });
    let runtime = runtime_with_factory(&dir, Arc::clone(&vault), factory);

    runtime.save_token("token-a".into()).unwrap();
    assert!(matches!(
        runtime.save_token("token-b".into()),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
    assert_eq!(
        vault.reveal(TELEGRAM_TOKEN_REFERENCE).unwrap().as_deref(),
        Some("token-a")
    );

    fake_a.push_batch(PollBatch {
        events: Vec::new(),
        cursor: None,
    });
    runtime.poll_once(0).unwrap();
    assert!(fake_a.poll_started.load(Ordering::Acquire));

    fake_b.set_check(Ok(ConnectorInfo {
        display_name: "@bot_b".into(),
    }));
    runtime.save_token("token-b".into()).unwrap();
    assert_eq!(
        vault.reveal(TELEGRAM_TOKEN_REFERENCE).unwrap().as_deref(),
        Some("token-b")
    );
    fake_b.push_batch(PollBatch {
        events: Vec::new(),
        cursor: None,
    });
    runtime.poll_once(0).unwrap();
    assert!(fake_b.poll_started.load(Ordering::Acquire));
}

#[test]
fn a_new_runtime_rebuilds_a_connector_from_the_saved_token() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    vault.put(TELEGRAM_TOKEN_REFERENCE, TOKEN).unwrap();
    let first = ConnectorRuntime::with_connector_for_test(
        &dir.path().join("tether.db").to_string_lossy(),
        Arc::clone(&vault),
        Arc::clone(&fake) as Arc<dyn ChatConnector>,
    )
    .unwrap();
    pair(&first, &fake);
    drop(first);

    let factory_connector = Arc::clone(&fake);
    let factory: ConnectorFactory =
        Arc::new(move |_| Ok(Arc::clone(&factory_connector) as Arc<dyn ChatConnector>));
    let runtime = runtime_with_factory(&dir, Arc::clone(&vault), factory);
    fake.push_batch(PollBatch {
        events: vec![message("chat-1", "/run 1 after restart")],
        cursor: Some("cursor-2".into()),
    });

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(
        result.actions,
        vec![ConnectorActionView::StartTask {
            chat_id: "chat-1".into(),
            project: "1".into(),
            task: "after restart".into(),
        }]
    );
}

#[test]
fn invalid_credentials_after_restart_stops_future_connector_use() {
    let fake = FakeChat::new(Err(ConnectorError::InvalidCredentials));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    vault.put(TELEGRAM_TOKEN_REFERENCE, TOKEN).unwrap();
    let factory_connector = Arc::clone(&fake);
    let factory: ConnectorFactory =
        Arc::new(move |_| Ok(Arc::clone(&factory_connector) as Arc<dyn ChatConnector>));
    let runtime = runtime_with_factory(&dir, vault, factory);

    assert!(matches!(
        runtime.poll_once(0),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
    assert!(matches!(
        runtime.current_connector(),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
}

#[test]
fn a_non_auth_check_failure_does_not_block_restart_polling() {
    let fake = FakeChat::new(Err(ConnectorError::Offline));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    vault.put(TELEGRAM_TOKEN_REFERENCE, TOKEN).unwrap();
    let factory_connector = Arc::clone(&fake);
    let factory: ConnectorFactory =
        Arc::new(move |_| Ok(Arc::clone(&factory_connector) as Arc<dyn ChatConnector>));
    let runtime = runtime_with_factory(&dir, vault, factory);
    fake.push_batch(PollBatch {
        events: Vec::new(),
        cursor: None,
    });

    assert!(runtime.poll_once(0).is_ok());
}

#[test]
fn status_shows_the_pairing_window() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(fake);

    let code = runtime.start_pairing().unwrap();
    let status = runtime.status();

    assert_eq!(code.len(), 6);
    assert!(code.bytes().all(|byte| byte.is_ascii_digit()));
    assert!(status.pairing_open_until_ms.is_some());
}

#[test]
fn pairing_links_the_chat_and_keeps_the_cursor() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));

    pair(&runtime, &fake);
    let status = runtime.status();

    assert_eq!(status.linked_chats.len(), 1);
    assert_eq!(status.linked_chats[0].chat_id, "chat-1");
    assert_eq!(status.pairing_open_until_ms, None);
}

#[test]
fn telegram_and_discord_keep_links_and_status_separate() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let database = dir.path().join("tether.db");
    let telegram_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@telegram_bot".into(),
    }));
    let discord_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "discord-bot".into(),
    }));
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        Arc::clone(&telegram_fake),
    );
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        Arc::clone(&discord_fake),
    );

    let telegram_code = telegram.start_pairing().unwrap();
    pair_chat(&telegram, &telegram_fake, "telegram-chat", &telegram_code);
    let discord_code = discord.start_pairing().unwrap();
    pair_chat(&discord, &discord_fake, "discord-chat", &discord_code);

    assert_eq!(telegram.status().linked_chats.len(), 1);
    assert_eq!(telegram.status().linked_chats[0].chat_id, "telegram-chat");
    assert_eq!(discord.status().linked_chats.len(), 1);
    assert_eq!(discord.status().linked_chats[0].chat_id, "discord-chat");

    telegram.unpair("telegram-chat".into()).unwrap();
    assert_eq!(telegram.status().linked_chats, Vec::new());
    assert_eq!(discord.status().linked_chats.len(), 1);

    let store = telegram.store.lock_or_recover();
    assert_eq!(store.list_links("telegram").unwrap(), Vec::new());
    assert_eq!(store.list_links("discord").unwrap().len(), 1);
    assert_eq!(store.list_links("discord").unwrap()[0].connector, "discord");
}

#[test]
fn discord_save_and_clear_use_only_discord_token_and_links() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let database = dir.path().join("tether.db");
    let discord_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "discord-bot".into(),
    }));
    let telegram_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@telegram_bot".into(),
    }));
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        Arc::clone(&discord_fake),
    );
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        Arc::clone(&telegram_fake),
    );

    discord.save_token(DISCORD_TOKEN.into()).unwrap();
    assert_eq!(
        vault.reveal(DISCORD_TOKEN_REFERENCE).unwrap().as_deref(),
        Some(DISCORD_TOKEN)
    );
    assert!(!vault.has(TELEGRAM_TOKEN_REFERENCE).unwrap());
    pair_named(&discord, &discord_fake, "discord-chat");
    pair_named(&telegram, &telegram_fake, "telegram-chat");

    discord.clear().unwrap();

    assert!(!vault.has(DISCORD_TOKEN_REFERENCE).unwrap());
    assert!(
        telegram
            .status()
            .linked_chats
            .iter()
            .any(|chat| chat.chat_id == "telegram-chat")
    );
    assert_eq!(discord.status().linked_chats, Vec::new());
}

#[test]
fn discord_factory_rejects_a_telegram_shaped_token() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let runtime = ConnectorRuntime::discord(
        dir.path().join("tether.db").to_string_lossy().into_owned(),
        Arc::clone(&vault),
    )
    .unwrap();

    assert!(matches!(
        runtime.save_token(TOKEN.into()),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
    assert!(!vault.has(DISCORD_TOKEN_REFERENCE).unwrap());
}

#[test]
fn each_kind_builds_only_the_token_shape_of_its_own_service() {
    assert!(ConnectorKind::Discord.factory()(DISCORD_TOKEN).is_ok());
    assert!(ConnectorKind::Discord.factory()(TOKEN).is_err());
    assert!(ConnectorKind::Telegram.factory()(TOKEN).is_ok());
    assert!(ConnectorKind::Telegram.factory()(DISCORD_TOKEN).is_err());
}

#[test]
fn unpairing_in_the_discord_runtime_leaves_the_telegram_link() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let database = dir.path().join("tether.db");
    let telegram_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@telegram_bot".into(),
    }));
    let discord_fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "discord-bot".into(),
    }));
    let telegram = runtime_for_kind(
        ConnectorKind::Telegram,
        &database,
        Arc::clone(&vault),
        Arc::clone(&telegram_fake),
    );
    let discord = runtime_for_kind(
        ConnectorKind::Discord,
        &database,
        Arc::clone(&vault),
        Arc::clone(&discord_fake),
    );
    pair_named(&telegram, &telegram_fake, "shared-id");
    pair_named(&discord, &discord_fake, "shared-id");

    discord.unpair("shared-id".into()).unwrap();

    assert_eq!(discord.status().linked_chats, Vec::new());
    assert_eq!(telegram.status().linked_chats.len(), 1);
}

#[test]
fn discord_runtime_rebuilds_a_connector_from_its_saved_token() {
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    vault.put(DISCORD_TOKEN_REFERENCE, DISCORD_TOKEN).unwrap();
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "discord-bot".into(),
    }));
    let first = ConnectorRuntime::with_connector_for_test_kind(
        ConnectorKind::Discord,
        &dir.path().join("tether.db").to_string_lossy(),
        Arc::clone(&vault),
        Arc::clone(&fake) as Arc<dyn ChatConnector>,
    )
    .unwrap();
    pair(&first, &fake);
    drop(first);

    let factory_connector = Arc::clone(&fake);
    let factory: ConnectorFactory =
        Arc::new(move |_| Ok(Arc::clone(&factory_connector) as Arc<dyn ChatConnector>));
    let runtime = runtime_with_factory_kind(ConnectorKind::Discord, &dir, vault, factory);
    fake.push_batch(PollBatch {
        events: vec![message("chat-1", "/run 1 after restart")],
        cursor: Some("cursor-2".into()),
    });

    assert_eq!(
        runtime.poll_once(0).unwrap().actions,
        vec![ConnectorActionView::StartTask {
            chat_id: "chat-1".into(),
            project: "1".into(),
            task: "after restart".into(),
        }]
    );
}

#[test]
fn discord_kind_keeps_approval_round_trip_behavior() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "discord-bot".into(),
    }));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    let runtime = ConnectorRuntime::with_connector_for_test_kind(
        ConnectorKind::Discord,
        &dir.path().join("tether.db").to_string_lossy(),
        vault,
        Arc::clone(&fake) as Arc<dyn ChatConnector>,
    )
    .unwrap();
    pair(&runtime, &fake);
    let token = runtime.announce_approval(
        "Session title".into(),
        "write_file".into(),
        "src/lib.rs".into(),
        "session-1".into(),
        "call-1".into(),
    );
    let sent_text = fake.sends().last().unwrap().text.clone();
    fake.push_batch(PollBatch {
        events: vec![Inbound::Action {
            chat: ChatId("chat-1".into()),
            action_id: "callback-1".into(),
            data: format!("ok:{token}"),
        }],
        cursor: None,
    });

    assert_eq!(
        runtime.poll_once(0).unwrap().actions,
        vec![ConnectorActionView::Approve { token }]
    );
    assert_eq!(
        fake.edits().last().unwrap().1,
        format!("{sent_text}\n\nApproved")
    );
}

#[test]
fn an_unlinked_run_is_ignored_without_a_reply() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    fake.push_batch(PollBatch {
        events: vec![message("unknown", "/run 1 fix the tests")],
        cursor: None,
    });

    assert_eq!(runtime.poll_once(0).unwrap().actions.len(), 0);
    assert_eq!(fake.sends().len(), 0);
}

#[test]
fn a_linked_run_returns_a_start_task_action() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    fake.push_batch(PollBatch {
        events: vec![message("chat-1", "/run 1 fix the tests")],
        cursor: Some("cursor-2".into()),
    });

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(
        result.actions,
        vec![ConnectorActionView::StartTask {
            chat_id: "chat-1".into(),
            project: "1".into(),
            task: "fix the tests".into(),
        }]
    );
}

#[path = "connectors_kind_tests.rs"]
mod connectors_kind_tests;
#[path = "connectors_tail_tests.rs"]
mod connectors_tail_tests;
