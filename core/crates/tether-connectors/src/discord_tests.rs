use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use super::connector::{
    Button, ChatConnector, ChatId, Connector, ConnectorError, Inbound, MessageRef, Outbound,
};
use super::discord::{
    DiscordConnector, DiscordHttp, DiscordHttpError, DiscordHttpFuture, DiscordReply,
};

struct RecordedRequest {
    method: String,
    path: String,
    body: Option<Value>,
    timeout: Duration,
}

struct FakeHttp {
    replies: Mutex<VecDeque<Result<DiscordReply, DiscordHttpError>>>,
    requests: Mutex<Vec<RecordedRequest>>,
}

impl FakeHttp {
    fn scripted(replies: Vec<DiscordReply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().map(Ok).collect()),
            requests: Mutex::new(Vec::new()),
        })
    }

    fn requests(&self) -> Vec<(String, String, Option<Value>)> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .map(|request| {
                (
                    request.method.clone(),
                    request.path.clone(),
                    request.body.clone(),
                )
            })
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

impl DiscordHttp for FakeHttp {
    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        timeout: Duration,
    ) -> DiscordHttpFuture<'_> {
        self.requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(RecordedRequest {
                method: method.to_owned(),
                path: path.to_owned(),
                body: body.and_then(|bytes| serde_json::from_slice(&bytes).ok()),
                timeout,
            });
        let reply = self
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
            .unwrap_or_else(|| Err(DiscordHttpError::new("missing fake reply")));
        Box::pin(std::future::ready(reply))
    }
}

#[allow(clippy::needless_pass_by_value)]
fn reply(status: u16, body: Value) -> DiscordReply {
    DiscordReply {
        status,
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

fn connector(http: Arc<FakeHttp>) -> DiscordConnector {
    DiscordConnector::with_http_for_test(
        "123456.fake-part.fake-secret",
        "https://example.test",
        http,
    )
    .unwrap_or_else(|error| panic!("test connector should build: {error}"))
}

#[test]
fn new_refuses_malformed_tokens_and_accepts_three_safe_parts() {
    for token in [
        "",
        "one.two",
        "one.two.three.four",
        ".two.three",
        "one..three",
        "one.two.",
        "one.two/three",
        "one.two?three",
        "one.two three",
    ] {
        assert!(matches!(
            DiscordConnector::new(token),
            Err(ConnectorError::InvalidCredentials)
        ));
    }

    assert!(DiscordConnector::new("123456.fake-part.fake_secret").is_ok());
}

#[tokio::test]
async fn check_uses_bot_username_and_hides_token_from_errors() {
    let token = "123456.fake-part.fake-secret";
    let http = FakeHttp::scripted(vec![reply(200, json!({"username": "tether"}))]);
    let connector = DiscordConnector::with_http_for_test(token, "https://example.test", http)
        .unwrap_or_else(|error| panic!("test connector should build: {error}"));

    assert_eq!(
        connector
            .check(CancellationToken::new())
            .await
            .unwrap()
            .display_name,
        "tether"
    );
    assert!(!format!("{connector:?}").contains(token));

    let failing = super::discord_tests::connector(FakeHttp::scripted(vec![reply(
        200,
        json!({"message": token}),
    )]));
    let error = failing.check(CancellationToken::new()).await.unwrap_err();
    assert!(!error.to_string().contains(token));
}

#[tokio::test]
async fn send_wraps_text_cuts_output_and_builds_safe_buttons() {
    let http = FakeHttp::scripted(vec![reply(200, json!({"id": "99"}))]);
    let connector = connector(http.clone());
    let sent = connector
        .send(Outbound {
            chat: ChatId("7".into()),
            text: format!("``` {}", "x".repeat(5_000)),
            buttons: vec![
                Button {
                    label: "Approve".into(),
                    data: "ok".into(),
                },
                Button {
                    label: "Deny".into(),
                    data: "no".into(),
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
    let body = http.requests()[0].2.clone().unwrap_or(Value::Null);
    let content = body["content"].as_str().unwrap_or("");
    assert!(content.chars().count() <= 1_900);
    assert!(content.starts_with("```\n"));
    assert!(content.ends_with("\n```"));
    assert_eq!(content.matches("```").count(), 2);
    assert!(!content.contains("``` ```"));
    assert_eq!(body["allowed_mentions"], json!({"parse": []}));
    assert_eq!(body["flags"], 4);
    assert_eq!(body["components"][0]["type"], 1);
    assert_eq!(body["components"][0]["components"][0]["type"], 2);
    assert_eq!(body["components"][0]["components"][0]["style"], 2);
    assert_eq!(body["components"][0]["components"][0]["custom_id"], "ok");
}

#[test]
fn code_block_escapes_backtick_runs_at_every_length() {
    for length in [3, 4, 5, 6, 7, 12] {
        let text = format!("{}middle{}", "`".repeat(length), "`".repeat(length));
        let body = crate::discord::discord_protocol::edit_body_for_test(&text);
        let content = body["content"].as_str().unwrap_or("");
        assert_eq!(content.matches("```").count(), 2, "run length {length}");
        assert!(content.starts_with("```\n"));
        assert!(content.ends_with("\n```"));
    }

    let long_text = format!("{}{}{}", "`".repeat(12), "x".repeat(5_000), "`".repeat(12));
    let body = crate::discord::discord_protocol::edit_body_for_test(&long_text);
    let content = body["content"].as_str().unwrap_or("");
    assert_eq!(content.chars().count(), 1_900);
    assert_eq!(content.matches("```").count(), 2);
}

#[tokio::test]
async fn send_refuses_button_limits_without_a_request() {
    let http = FakeHttp::scripted(Vec::new());
    let connector = connector(http.clone());
    let too_long = connector
        .send(Outbound {
            chat: ChatId("7".into()),
            text: "hello".into(),
            buttons: vec![Button {
                label: "long".into(),
                data: "x".repeat(101),
            }],
        })
        .await;
    assert!(matches!(too_long, Err(ConnectorError::Protocol(_))));

    let too_many = connector
        .send(Outbound {
            chat: ChatId("7".into()),
            text: "hello".into(),
            buttons: (0..6)
                .map(|index| Button {
                    label: index.to_string(),
                    data: index.to_string(),
                })
                .collect(),
        })
        .await;
    assert!(matches!(too_many, Err(ConnectorError::Protocol(_))));
    assert_eq!(http.requests().len(), 0);
}

#[tokio::test]
async fn edit_clears_components_and_ack_posts_type_six() {
    let http = FakeHttp::scripted(vec![reply(200, json!({"id": "99"})), reply(200, json!({}))]);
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
    connector.ack("7/token").await.unwrap();
    let requests = http.requests();
    assert_eq!(requests[0].0, "PATCH");
    assert_eq!(requests[0].1, "/channels/7/messages/99");
    assert_eq!(
        requests[0].2.as_ref().map(|body| &body["components"]),
        Some(&json!([]))
    );
    assert_eq!(requests[1].0, "POST");
    assert_eq!(requests[1].1, "/interactions/7/token/callback");
    assert_eq!(requests[1].2, Some(json!({"type": 6})));
    assert_eq!(http.timeouts().len(), 2);
}

#[tokio::test]
async fn ack_refuses_an_id_without_a_slash() {
    let http = FakeHttp::scripted(Vec::new());
    let connector = connector(http.clone());

    assert!(matches!(
        connector.ack("bad-id").await,
        Err(ConnectorError::Protocol(_))
    ));
    assert_eq!(http.requests().len(), 0);
}

#[tokio::test]
async fn path_ids_are_validated_before_any_request() {
    let http = FakeHttp::scripted(vec![reply(200, json!({"id": "99"}))]);
    let connector = connector(http.clone());
    let bad_values = [
        "/",
        "..",
        "?",
        "#",
        " ",
        "",
        "123456789012345678901234567890123",
    ];

    for value in bad_values {
        assert_invalid_path_id(&connector, value).await;
    }

    for action_id in [
        "/safe-token",
        "7/?",
        "7/#",
        "7/space token",
        "7/",
        "7/a/b",
        "7/.",
        "7/..",
        "123456789012345678901234567890123/safe-token",
    ] {
        assert_invalid_action_id(&connector, action_id).await;
    }

    assert_eq!(http.requests().len(), 0);
}

async fn assert_invalid_path_id(connector: &DiscordConnector, value: &str) {
    assert_eq!(
        connector
            .send(Outbound {
                chat: ChatId(value.into()),
                text: "hello".into(),
                buttons: Vec::new(),
            })
            .await,
        Err(ConnectorError::Protocol(
            "Discord ID must contain 1 to 32 ASCII digits".into(),
        ))
    );
    assert_eq!(
        connector
            .edit(
                &MessageRef {
                    chat: ChatId("7".into()),
                    id: value.into(),
                },
                "done",
            )
            .await,
        Err(ConnectorError::Protocol(
            "Discord ID must contain 1 to 32 ASCII digits".into(),
        ))
    );
}

async fn assert_invalid_action_id(connector: &DiscordConnector, action_id: &str) {
    let expected = if action_id.starts_with('/') || action_id.starts_with('1') {
        "Discord ID must contain 1 to 32 ASCII digits"
    } else {
        "Discord interaction token has invalid characters or length"
    };
    assert_eq!(
        connector.ack(action_id).await,
        Err(ConnectorError::Protocol(expected.into()))
    );
}

#[tokio::test]
async fn maps_rate_limit_authentication_and_server_errors() {
    let cases = [
        (
            429,
            json!({"retry_after": 1.5}),
            ConnectorError::RateLimited {
                retry_after_ms: 1_500,
            },
        ),
        (
            429,
            json!({"retry_after": 0.2}),
            ConnectorError::RateLimited {
                retry_after_ms: 200,
            },
        ),
        (401, json!({}), ConnectorError::InvalidCredentials),
        (503, json!({}), ConnectorError::Offline),
    ];
    for (status, body, expected) in cases {
        let connector = connector(FakeHttp::scripted(vec![reply(status, body)]));
        assert_eq!(
            connector.check(CancellationToken::new()).await,
            Err(expected)
        );
    }
}

#[test]
fn real_client_rejects_non_https_base_url() {
    assert!(
        DiscordConnector::real_for_test("123456.fake-part.fake-secret", "http://example.test")
            .is_err()
    );
}

#[test]
fn dropped_events_without_a_runtime_returns_zero() {
    let connector = connector(FakeHttp::scripted(Vec::new()));
    assert_eq!(connector.dropped_events(), 0);
}

#[tokio::test]
async fn loopback_real_transport_builds_tls_without_panic() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap_or_else(|error| panic!("loopback listener should bind: {error}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|error| panic!("loopback listener should have an address: {error}"))
        .port();
    tokio::spawn(async move {
        drop(listener.accept().await);
    });

    let mut transport = crate::discord::discord_ws::new_transport_for_test();
    let result = transport
        .connect(
            &format!("wss://127.0.0.1:{port}/gateway"),
            CancellationToken::new(),
        )
        .await;
    assert!(result.is_err());
}

#[test]
fn protocol_event_mapping_drops_bots_and_non_supported_events() {
    let events = [
        json!({"t":"MESSAGE_CREATE","d":{"id":"1","channel_id":"7","content":"dm","author":{"bot":false}}}),
        json!({"t":"MESSAGE_CREATE","d":{"channel_id":"8","guild_id":"9","content":"server","author":{"bot":false}}}),
        json!({"t":"MESSAGE_CREATE","d":{"channel_id":"9","content":"bot","author":{"bot":true}}}),
        json!({"t":"INTERACTION_CREATE","d":{"id":"i","token":"t","type":3,"channel_id":"7","data":{"custom_id":"ok"}}}),
        json!({"t":"INTERACTION_CREATE","d":{"id":"i2","token":"t2","type":2,"channel_id":"7","data":{"custom_id":"ignored"}}}),
    ];
    let mapped = events
        .iter()
        .filter_map(crate::discord::discord_protocol::parse_dispatch)
        .collect::<Vec<_>>();

    assert_eq!(
        mapped,
        vec![
            Inbound::Message {
                chat: ChatId("7".into()),
                private: true,
                text: "dm".into()
            },
            Inbound::Message {
                chat: ChatId("8".into()),
                private: false,
                text: "server".into()
            },
            Inbound::Action {
                chat: ChatId("7".into()),
                action_id: "i/t".into(),
                data: "ok".into()
            },
        ]
    );
}

#[test]
fn reconnect_delay_grows_from_one_second_to_sixty() {
    let steps = (0..9)
        .map(super::discord::default_delay)
        .collect::<Vec<_>>();

    assert_eq!(
        steps,
        [1, 2, 4, 8, 16, 32, 60, 60, 60].map(Duration::from_secs)
    );
}
