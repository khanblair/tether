use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::connector::{
    Button, ChatConnector, ChatId, Connector, ConnectorError, Inbound, MessageRef, Outbound,
};
use super::telegram::{TelegramConnector, TelegramHttp, TelegramHttpError, TelegramReply};

struct RecordedRequest {
    method: String,
    body: Value,
    timeout: Duration,
}

struct FakeHttp {
    replies: Mutex<VecDeque<Result<TelegramReply, TelegramHttpError>>>,
    requests: Mutex<Vec<RecordedRequest>>,
    pending: bool,
}

impl FakeHttp {
    fn scripted(replies: Vec<TelegramReply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().map(Ok).collect()),
            requests: Mutex::new(Vec::new()),
            pending: false,
        })
    }

    fn pending() -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(VecDeque::new()),
            requests: Mutex::new(Vec::new()),
            pending: true,
        })
    }

    fn failure() -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(VecDeque::from([Err(TelegramHttpError::new(
                "network failure",
            ))])),
            requests: Mutex::new(Vec::new()),
            pending: false,
        })
    }

    fn requests(&self) -> Vec<(String, Value)> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|request| (request.method.clone(), request.body.clone()))
            .collect()
    }

    fn timeouts(&self) -> Vec<Duration> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|request| request.timeout)
            .collect()
    }
}

impl TelegramHttp for FakeHttp {
    fn post_json(
        &self,
        method: &str,
        body: Vec<u8>,
        timeout: Duration,
    ) -> super::telegram::TelegramHttpFuture<'_> {
        let method = method.to_owned();
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(RecordedRequest {
                method,
                body,
                timeout,
            });

        if self.pending {
            return Box::pin(std::future::pending());
        }

        let reply = self
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
            .unwrap_or_else(|| Err(TelegramHttpError::new("missing fake reply")));
        Box::pin(std::future::ready(reply))
    }
}

#[allow(clippy::needless_pass_by_value)]
fn reply(status: u16, body: Value) -> TelegramReply {
    TelegramReply {
        status,
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

fn connector(http: Arc<FakeHttp>) -> TelegramConnector {
    TelegramConnector::with_http_for_test("token-for-test", "https://example.test", http)
        .unwrap_or_else(|error| panic!("test connector should build: {error}"))
}

#[tokio::test]
async fn check_returns_username_and_rejects_unauthorized() {
    let valid = connector(FakeHttp::scripted(vec![reply(
        200,
        json!({"ok": true, "result": {"username": "tether_bot"}}),
    )]));

    assert_eq!(
        valid.check(CancellationToken::new()).await,
        Ok(super::connector::ConnectorInfo {
            display_name: "@tether_bot".into(),
        })
    );

    let unauthorized = connector(FakeHttp::scripted(vec![reply(401, json!({}))]));

    assert_eq!(
        unauthorized.check(CancellationToken::new()).await,
        Err(ConnectorError::InvalidCredentials)
    );
}

#[tokio::test]
async fn poll_parses_supported_events_and_advances_to_highest_update() {
    let http = FakeHttp::scripted(vec![reply(
        200,
        json!({
            "ok": true,
            "result": [
                {"update_id": 10, "message": {"chat": {"id": 7, "type": "private"}, "text": "hello"}},
                {"update_id": 11, "callback_query": {"id": "callback-1", "data": "ok:abc", "message": {"chat": {"id": 7, "type": "private"}}}},
                {"update_id": 12, "message": {"chat": {"id": -9, "type": "group"}, "text": "group"}},
                {"update_id": 13, "message": {"chat": {"id": 7, "type": "private"}, "sticker": {}}},
                {"update_id": 14, "edited_message": {"chat": {"id": 7, "type": "private"}, "text": "edited"}}
            ]
        }),
    )]);
    let connector = connector(http.clone());

    let batch = connector
        .poll(None, Duration::from_secs(70), CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("poll should succeed: {error}"));

    assert_eq!(
        batch.events,
        vec![
            Inbound::Message {
                chat: ChatId("7".into()),
                private: true,
                text: "hello".into(),
            },
            Inbound::Action {
                chat: ChatId("7".into()),
                action_id: "callback-1".into(),
                data: "ok:abc".into(),
            },
            Inbound::Message {
                chat: ChatId("-9".into()),
                private: false,
                text: "group".into(),
            },
        ]
    );
    assert_eq!(batch.cursor, Some("14".into()));
    assert_eq!(http.requests()[0].0, "getUpdates");
}

#[tokio::test]
async fn poll_sends_cursor_offset_and_bounded_wait() {
    let http = FakeHttp::scripted(vec![reply(200, json!({"ok": true, "result": []}))]);
    let connector = connector(http.clone());

    let result = connector
        .poll(
            Some("41".into()),
            Duration::from_secs(75),
            CancellationToken::new(),
        )
        .await;

    assert!(result.is_ok());
    assert_eq!(http.requests()[0].1["offset"], 42);
    assert_eq!(http.requests()[0].1["timeout"], 50);
    assert_eq!(
        http.requests()[0].1["allowed_updates"],
        json!(["message", "callback_query"])
    );
    assert_eq!(http.timeouts(), vec![Duration::from_secs(85)]);
}

#[tokio::test]
async fn poll_maps_http_and_protocol_errors() {
    let cases = [
        (409, json!({}), ConnectorError::Conflict),
        (
            429,
            json!({"parameters": {"retry_after": 3}}),
            ConnectorError::RateLimited {
                retry_after_ms: 3_000,
            },
        ),
        (502, json!({}), ConnectorError::Offline),
        (
            200,
            json!({"ok": false, "description": "bad response"}),
            ConnectorError::Protocol("bad response".into()),
        ),
    ];

    for (status, body, expected) in cases {
        let connector = connector(FakeHttp::scripted(vec![reply(status, body)]));
        let actual = connector
            .poll(None, Duration::from_secs(1), CancellationToken::new())
            .await
            .err()
            .unwrap_or_else(|| panic!("poll should fail for status {status}"));

        assert_eq!(actual, expected);
    }

    let connector = connector(FakeHttp::scripted(vec![TelegramReply {
        status: 200,
        body: b"not json".to_vec(),
    }]));

    assert_eq!(
        connector
            .poll(None, Duration::from_secs(1), CancellationToken::new())
            .await,
        Err(ConnectorError::Protocol("invalid Telegram JSON".into()))
    );

    let network_connector = TelegramConnector::with_http_for_test(
        "token-for-test",
        "https://example.test",
        FakeHttp::failure(),
    )
    .unwrap_or_else(|error| panic!("test connector should build: {error}"));

    assert_eq!(
        network_connector
            .poll(None, Duration::from_secs(1), CancellationToken::new())
            .await,
        Err(ConnectorError::Offline)
    );
}

#[tokio::test]
async fn cancelled_poll_stops_without_waiting_for_http() {
    let cancel = CancellationToken::new();
    let http = FakeHttp::pending();
    let connector = connector(http.clone());
    let task = tokio::spawn(poll_for_cancellation(connector, cancel.clone()));

    // Let the task send its request and wait on it before cancelling.
    tokio::task::yield_now().await;
    assert_eq!(http.requests().len(), 1);
    cancel.cancel();

    let finished = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap_or_else(|_| panic!("cancelled poll should return within 5 seconds"));

    assert_eq!(
        finished.unwrap_or_else(|error| panic!("poll task should finish: {error}")),
        Err(ConnectorError::Cancelled)
    );
}

#[tokio::test]
async fn poll_with_a_cancelled_token_sends_nothing() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let http = FakeHttp::scripted(vec![reply(200, json!({"ok": true, "result": []}))]);
    let connector = connector(http.clone());

    assert_eq!(
        connector.poll(None, Duration::from_secs(50), cancel).await,
        Err(ConnectorError::Cancelled)
    );
    assert_eq!(http.requests(), Vec::<(String, Value)>::new());
}

#[tokio::test]
async fn only_private_chats_are_marked_private() {
    let chats = [
        ("private", true),
        ("group", false),
        ("supergroup", false),
        ("channel", false),
        ("unknown", false),
    ];
    let result = chats
        .iter()
        .enumerate()
        .map(|(index, (kind, _))| {
            json!({"update_id": index, "message": {"chat": {"id": 5, "type": kind}, "text": "hi"}})
        })
        .collect::<Vec<_>>();
    let connector = connector(FakeHttp::scripted(vec![reply(
        200,
        json!({"ok": true, "result": result}),
    )]));

    let batch = connector
        .poll(None, Duration::from_secs(1), CancellationToken::new())
        .await
        .unwrap_or_else(|error| panic!("poll should succeed: {error}"));
    let flags = batch
        .events
        .iter()
        .map(|event| matches!(event, Inbound::Message { private: true, .. }))
        .collect::<Vec<_>>();

    assert_eq!(flags, chats.map(|(_, private)| private));
}

async fn poll_for_cancellation(
    connector: TelegramConnector,
    cancel: CancellationToken,
) -> Result<super::connector::PollBatch, ConnectorError> {
    connector.poll(None, Duration::from_secs(50), cancel).await
}

#[tokio::test]
async fn send_cuts_text_and_uses_plain_inline_buttons() {
    let http = FakeHttp::scripted(vec![reply(
        200,
        json!({"ok": true, "result": {"message_id": 99}}),
    )]);
    let connector = connector(http.clone());
    let text = "x".repeat(5_000);

    let sent = connector
        .send(Outbound {
            chat: ChatId("7".into()),
            text,
            buttons: vec![
                Button {
                    label: "Approve".into(),
                    data: "ok:abc".into(),
                },
                Button {
                    label: "Deny".into(),
                    data: "no:abc".into(),
                },
            ],
        })
        .await
        .unwrap_or_else(|error| panic!("send should succeed: {error}"));

    assert_eq!(
        sent,
        MessageRef {
            chat: ChatId("7".into()),
            id: "99".into()
        }
    );
    let body = &http.requests()[0].1;
    assert_eq!(body["text"].as_str().map(str::len), Some(3_500));
    assert!(body.get("parse_mode").is_none());
    assert_eq!(
        body["reply_markup"]["inline_keyboard"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

#[tokio::test]
async fn send_rejects_button_data_over_telegram_limit() {
    let http = FakeHttp::scripted(Vec::new());
    let connector = connector(http.clone());

    assert_eq!(
        connector
            .send(Outbound {
                chat: ChatId("7".into()),
                text: "hello".into(),
                buttons: vec![Button {
                    label: "Too long".into(),
                    data: "x".repeat(65),
                }],
            })
            .await,
        Err(ConnectorError::Protocol(
            "Telegram callback data is longer than 64 bytes".into()
        ))
    );
    assert_eq!(http.requests(), Vec::<(String, Value)>::new());
}

#[tokio::test]
async fn edit_removes_keyboard_and_ack_answers_callback() {
    let http = FakeHttp::scripted(vec![
        reply(200, json!({"ok": true, "result": true})),
        reply(200, json!({"ok": true, "result": true})),
    ]);
    let connector = connector(http.clone());

    connector
        .edit(
            &MessageRef {
                chat: ChatId("7".into()),
                id: "99".into(),
            },
            "done",
        )
        .await
        .unwrap_or_else(|error| panic!("edit should succeed: {error}"));
    connector
        .ack("callback-1")
        .await
        .unwrap_or_else(|error| panic!("ack should succeed: {error}"));

    let requests = http.requests();
    assert_eq!(requests[0].0, "editMessageText");
    assert_eq!(
        requests[0].1["reply_markup"],
        json!({"inline_keyboard": []})
    );
    assert_eq!(
        requests[1],
        (
            "answerCallbackQuery".into(),
            json!({"callback_query_id": "callback-1"})
        )
    );
}

#[tokio::test]
async fn connector_errors_and_debug_never_show_token() {
    let token = "token-for-test";
    let connector = TelegramConnector::with_http_for_test(
        token,
        "https://example.test",
        FakeHttp::scripted(vec![reply(200, json!({"ok": false, "description": token}))]),
    )
    .unwrap_or_else(|error| panic!("test connector should build: {error}"));

    let debug = format!("{connector:?}");
    let error = connector
        .poll(None, Duration::from_secs(1), CancellationToken::new())
        .await
        .err()
        .unwrap_or_else(|| panic!("poll should fail"));

    assert!(!debug.contains(token));
    assert!(!error.to_string().contains(token));
}

#[test]
fn new_refuses_tokens_that_are_not_bot_token_shaped() {
    for token in [
        "",
        "123456",
        ":abc",
        "123456:",
        "12a:abc",
        "123456:ab/cd",
        "123456:ab?cd",
        "123456:ab#cd",
        "123456:ab cd",
        "123456:ab\ncd",
    ] {
        assert!(
            matches!(
                TelegramConnector::new(token),
                Err(ConnectorError::InvalidCredentials)
            ),
            "token {token:?} should be refused"
        );
    }
    assert!(TelegramConnector::new("123456789:AAH-x_Y0z").is_ok());
}

#[test]
fn real_client_rejects_http_base_url() {
    assert!(TelegramConnector::real_for_test("token-for-test", "http://example.test").is_err());
}
