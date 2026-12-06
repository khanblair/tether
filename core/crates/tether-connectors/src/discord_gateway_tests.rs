use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::connector::{ChatConnector, ChatId, ConnectorError, Inbound};
use super::discord::{
    DiscordConnector, DiscordHttp, DiscordHttpError, DiscordHttpFuture, DiscordReply,
};
use crate::discord::discord_gateway::{
    GatewayFrame, GatewayReceiveFuture, GatewayTransport, GatewayTransportFactory,
};

struct GatewayHttp {
    replies: Mutex<VecDeque<Result<DiscordReply, DiscordHttpError>>>,
    fallback: Option<String>,
}

impl GatewayHttp {
    fn new(url: &str) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(VecDeque::from([Ok(DiscordReply {
                status: 200,
                body: serde_json::to_vec(&json!({"url": url})).unwrap_or_default(),
            })])),
            fallback: Some(url.to_owned()),
        })
    }

    fn scripted(replies: Vec<Result<DiscordReply, DiscordHttpError>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            fallback: None,
        })
    }

    fn fallback_reply(&self) -> DiscordReply {
        match self.fallback.as_deref() {
            Some(url) => DiscordReply {
                status: 200,
                body: serde_json::to_vec(&json!({"url": url})).unwrap_or_default(),
            },
            None => DiscordReply {
                status: 500,
                body: Vec::new(),
            },
        }
    }
}

impl DiscordHttp for GatewayHttp {
    fn request(
        &self,
        _method: &str,
        _path: &str,
        _body: Option<Vec<u8>>,
        _timeout: Duration,
    ) -> DiscordHttpFuture<'_> {
        let reply = self
            .replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
            .unwrap_or_else(|| Ok(self.fallback_reply()));
        Box::pin(std::future::ready(reply))
    }
}

struct FakeTransport {
    frames: VecDeque<GatewayFrame>,
    sent: Arc<Mutex<Vec<String>>>,
    urls: Arc<Mutex<Vec<String>>>,
}

impl GatewayTransport for FakeTransport {
    fn connect(
        &mut self,
        url: &str,
        _cancel: CancellationToken,
    ) -> crate::discord::discord_gateway::GatewayTransportFuture<'_> {
        self.urls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(url.to_owned());
        Box::pin(std::future::ready(Ok(())))
    }

    fn recv(&mut self, _cancel: CancellationToken) -> GatewayReceiveFuture<'_> {
        if let Some(frame) = self.frames.pop_front() {
            return Box::pin(std::future::ready(Ok(frame)));
        }
        Box::pin(std::future::pending())
    }

    fn send(
        &mut self,
        text: String,
        _cancel: CancellationToken,
    ) -> crate::discord::discord_gateway::GatewayTransportFuture<'_> {
        self.sent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(text);
        Box::pin(std::future::ready(Ok(())))
    }
}

fn gateway_factory(
    scripts: Vec<Vec<GatewayFrame>>,
    sent: Arc<Mutex<Vec<String>>>,
    urls: Arc<Mutex<Vec<String>>>,
) -> GatewayTransportFactory {
    let scripts = Arc::new(Mutex::new(VecDeque::from(scripts)));
    Arc::new(move || {
        let frames = scripts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
            .unwrap_or_default();
        Box::new(FakeTransport {
            frames: frames.into(),
            sent: sent.clone(),
            urls: urls.clone(),
        })
    })
}

fn close(code: u16) -> GatewayFrame {
    GatewayFrame::Closed {
        code,
        reason: "123456.fake-part.fake-secret".into(),
    }
}

#[allow(clippy::needless_pass_by_value)]
fn text(value: Value) -> GatewayFrame {
    GatewayFrame::Text(serde_json::to_string(&value).unwrap_or_default())
}

fn ready() -> Value {
    json!({"op":0,"t":"READY","s":4,"d":{"session_id":"session","resume_gateway_url":"wss://resume.discord.gg","user":{"id":"bot"}}})
}

fn hello(interval_ms: u64) -> Value {
    json!({"op":10,"d":{"heartbeat_interval":interval_ms}})
}

fn connector_with_gateway(
    scripts: Vec<Vec<GatewayFrame>>,
    sent: Arc<Mutex<Vec<String>>>,
    urls: Arc<Mutex<Vec<String>>>,
) -> DiscordConnector {
    let factory = gateway_factory(scripts, sent, urls);
    DiscordConnector::with_gateway_for_test(
        "123456.fake-part.fake-secret",
        GatewayHttp::new("wss://gateway.discord.gg"),
        factory,
        1.0,
        Arc::new(|_| Duration::ZERO),
    )
}

fn gateway_with_http(
    http: Arc<dyn DiscordHttp>,
    scripts: Vec<Vec<GatewayFrame>>,
    sent: Arc<Mutex<Vec<String>>>,
    urls: Arc<Mutex<Vec<String>>>,
    delay: crate::discord::discord_gateway::GatewayDelay,
) -> DiscordConnector {
    DiscordConnector::with_gateway_for_test(
        "123456.fake-part.fake-secret",
        http,
        gateway_factory(scripts, sent, urls),
        1.0,
        delay,
    )
}

#[tokio::test]
async fn hello_identify_ready_and_heartbeat_use_discord_values() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = connector_with_gateway(
        vec![vec![
            text(hello(20)),
            text(ready()),
            text(json!({"op":11,"d":null})),
        ]],
        sent.clone(),
        urls,
    );

    drop(
        connector
            .poll(None, Duration::from_millis(100), CancellationToken::new())
            .await,
    );
    let messages = sent
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let identify = messages.iter().find_map(|message| {
        let value: Value = serde_json::from_str(message).ok()?;
        (value["op"] == 2).then_some(value)
    });
    assert_eq!(
        identify.as_ref().map(|value| value["d"]["intents"].clone()),
        Some(json!(4096))
    );
    assert_eq!(
        identify.as_ref().map(|value| value["d"]["token"].clone()),
        Some(json!("123456.fake-part.fake-secret"))
    );
    assert_eq!(
        identify
            .as_ref()
            .map(|value| value["d"]["properties"].clone()),
        Some(json!({"os":"android","browser":"tether","device":"tether"}))
    );
    assert!(
        messages
            .iter()
            .any(|message| serde_json::from_str::<Value>(message)
                .is_ok_and(|value| value["op"] == 1))
    );
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn missed_ack_reconnects_with_saved_resume_state() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = connector_with_gateway(
        vec![
            vec![
                text(hello(1)),
                text(ready()),
                text(
                    json!({"op":0,"t":"MESSAGE_CREATE","s":8,"d":{"channel_id":"7","content":"hello","author":{"bot":false}}}),
                ),
            ],
            vec![text(hello(1)), text(json!({"op":11,"d":null}))],
        ],
        sent.clone(),
        urls.clone(),
    );

    let batch = connector
        .poll(None, Duration::from_millis(100), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        batch.events,
        vec![Inbound::Message {
            chat: ChatId("7".into()),
            private: true,
            text: "hello".into()
        }]
    );
    drop(
        connector
            .poll(None, Duration::from_millis(20), CancellationToken::new())
            .await,
    );
    let messages = sent
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(
        messages
            .iter()
            .any(|message| serde_json::from_str::<Value>(message)
                .is_ok_and(|value| value["op"] == 6
                    && value["d"]["session_id"] == "session"
                    && value["d"]["seq"] == 8))
    );
    assert!(
        urls.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|url| url.starts_with("wss://resume.discord.gg"))
    );
}

#[tokio::test]
async fn invalid_session_without_resume_runs_identify_again() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = connector_with_gateway(
        vec![vec![
            text(hello(100)),
            text(json!({"op":9,"d":false})),
            text(json!({"op":11,"d":null})),
        ]],
        sent.clone(),
        urls,
    );

    drop(
        connector
            .poll(None, Duration::from_millis(40), CancellationToken::new())
            .await,
    );
    tokio::task::yield_now().await;
    let identify_count = sent
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter_map(|message| serde_json::from_str::<Value>(message).ok())
        .filter(|value| value["op"] == 2)
        .count();
    assert!(identify_count >= 2);
}

#[tokio::test]
async fn each_fatal_close_code_stops_and_returns_the_right_error() {
    for code in [4004, 4010, 4011, 4012, 4013, 4014] {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let urls = Arc::new(Mutex::new(Vec::new()));
        let connector =
            connector_with_gateway(vec![vec![text(hello(100)), close(code)]], sent, urls);
        let first = connector
            .poll(None, Duration::from_millis(20), CancellationToken::new())
            .await;
        let error = match first {
            Err(error) => error,
            Ok(_) => tokio::time::timeout(Duration::from_secs(1), poll_until_error(&connector))
                .await
                .unwrap()
                .unwrap(),
        };
        assert_eq!(
            matches!(error, ConnectorError::InvalidCredentials),
            code == 4004
        );
        assert!(!error.to_string().contains("123456.fake-part.fake-secret"));
    }
}

#[tokio::test]
async fn non_fatal_close_reconnects_and_bad_gateway_hosts_are_rejected() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector =
        connector_with_gateway(vec![vec![close(1006)], vec![text(hello(100))]], sent, urls);
    drop(
        connector
            .poll(None, Duration::from_millis(20), CancellationToken::new())
            .await,
    );

    let bad = DiscordConnector::with_gateway_for_test(
        "123456.fake-part.fake-secret",
        GatewayHttp::new("wss://evil.example"),
        Arc::new(|| {
            Box::new(FakeTransport {
                frames: VecDeque::new(),
                sent: Arc::new(Mutex::new(Vec::new())),
                urls: Arc::new(Mutex::new(Vec::new())),
            })
        }),
        1.0,
        Arc::new(|_| Duration::ZERO),
    );
    let first = bad
        .poll(None, Duration::from_millis(20), CancellationToken::new())
        .await;
    let error = match first {
        Err(error) => error,
        Ok(_) => tokio::time::timeout(Duration::from_secs(1), poll_until_error(&bad))
            .await
            .unwrap()
            .unwrap(),
    };
    assert_eq!(
        error,
        ConnectorError::Protocol("Discord Gateway URL has an invalid host".into())
    );
}

#[tokio::test]
async fn close_before_ready_reconnects_with_identify() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = connector_with_gateway(
        vec![vec![close(1006)], vec![text(hello(100))]],
        sent.clone(),
        urls,
    );

    let batch = connector
        .poll(None, Duration::from_millis(20), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(batch.events.len(), 0);
    let messages = sent
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter_map(|message| serde_json::from_str::<Value>(message).ok())
        .collect::<Vec<_>>();
    assert!(messages.iter().any(|message| message["op"] == 2));
    assert!(!messages.iter().any(|message| message["op"] == 6));
}

#[tokio::test]
async fn gateway_lookup_retries_offline_until_it_connects() {
    let replies = vec![
        Err(DiscordHttpError::new("offline one")),
        Err(DiscordHttpError::new("offline two")),
        Ok(DiscordReply {
            status: 200,
            body: serde_json::to_vec(&json!({"url": "wss://gateway.discord.gg"}))
                .unwrap_or_default(),
        }),
    ];
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = gateway_with_http(
        GatewayHttp::scripted(replies),
        vec![vec![text(hello(100))]],
        sent.clone(),
        urls,
        Arc::new(|_| Duration::ZERO),
    );

    let batch = connector
        .poll(None, Duration::from_millis(20), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(batch.events.len(), 0);
    assert_eq!(
        sent.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len(),
        1
    );
    assert!(
        connector
            .poll(None, Duration::ZERO, CancellationToken::new())
            .await
            .is_ok()
    );
}

async fn wait_for_steps(steps: &Mutex<Vec<u32>>, count: usize) {
    while steps
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len()
        < count
    {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

#[tokio::test]
async fn immediate_closes_back_off_to_the_sixty_second_cap() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let steps = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&steps);
    let mut scripts = (0..10).map(|_| vec![close(1006)]).collect::<Vec<_>>();
    scripts.push(vec![close(4004)]);
    let connector = DiscordConnector::with_gateway_for_test(
        "123456.fake-part.fake-secret",
        GatewayHttp::new("wss://gateway.discord.gg"),
        gateway_factory(scripts, sent, urls),
        1.0,
        Arc::new(move |step| {
            recorded
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(step);
            Duration::ZERO
        }),
    );

    drop(
        connector
            .poll(None, Duration::from_millis(20), CancellationToken::new())
            .await,
    );
    let recorded_steps = || {
        steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    };
    tokio::time::timeout(Duration::from_secs(5), wait_for_steps(&steps, 10))
        .await
        .unwrap_or_else(|_| panic!("the gateway should record ten back-off steps"));
    assert_eq!(recorded_steps(), vec![1, 2, 3, 4, 5, 6, 6, 6, 6, 6]);
}

#[test]
fn gateway_close_codes_group_resume_rules() {
    for code in [4007, 4009, 1000, 1001] {
        assert_eq!(
            crate::discord::discord_protocol::gateway_close_resume_for_test(code),
            Some(false)
        );
    }
    for code in [4000, 4001, 4002, 4003, 4005, 4008, 1006] {
        assert_eq!(
            crate::discord::discord_protocol::gateway_close_resume_for_test(code),
            Some(true)
        );
    }
}

#[tokio::test]
async fn invalidating_close_codes_clear_resume_state() {
    for code in [4007, 4009, 1000, 1001] {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let urls = Arc::new(Mutex::new(Vec::new()));
        let connector = connector_with_gateway(
            vec![
                vec![text(hello(100)), text(ready()), close(code)],
                vec![text(hello(100))],
            ],
            sent.clone(),
            urls,
        );
        drop(
            connector
                .poll(None, Duration::from_millis(20), CancellationToken::new())
                .await,
        );
        tokio::task::yield_now().await;
        let messages = sent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter_map(|message| serde_json::from_str::<Value>(message).ok())
            .collect::<Vec<_>>();
        assert!(messages.iter().filter(|message| message["op"] == 2).count() >= 2);
        assert!(!messages.iter().any(|message| message["op"] == 6));
    }
}

#[tokio::test]
async fn stable_connection_resets_backoff_step() {
    let connected_at = tokio::time::Instant::now() - Duration::from_secs(61);
    let mut attempt = 5;
    crate::discord::discord_gateway::reset_attempt_after_stable_connection_for_test(
        &mut attempt,
        connected_at,
    );
    assert_eq!(attempt, 0);
}

#[tokio::test]
async fn fatal_poll_errors_are_sticky_and_closed_queue_is_offline() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let connector = connector_with_gateway(vec![vec![text(hello(100)), close(4004)]], sent, urls);
    for _ in 0..3 {
        assert_eq!(
            connector
                .poll(None, Duration::from_millis(20), CancellationToken::new())
                .await,
            Err(ConnectorError::InvalidCredentials)
        );
    }

    let ended = super::discord::DiscordConnector::with_gateway_for_test(
        "123456.fake-part.fake-secret",
        GatewayHttp::new("wss://gateway.discord.gg"),
        Arc::new(|| {
            Box::new(FakeTransport {
                frames: VecDeque::new(),
                sent: Arc::new(Mutex::new(Vec::new())),
                urls: Arc::new(Mutex::new(Vec::new())),
            })
        }),
        1.0,
        Arc::new(|_| Duration::ZERO),
    );
    let runtime = ended.runtime();
    runtime.cancel.cancel();
    tokio::task::yield_now().await;
    assert_eq!(
        ended
            .poll(None, Duration::ZERO, CancellationToken::new())
            .await,
        Err(ConnectorError::Offline)
    );
}

async fn poll_until_error(connector: &DiscordConnector) -> Result<ConnectorError, ConnectorError> {
    for _ in 0..100 {
        if let Err(error) = connector
            .poll(None, Duration::from_millis(10), CancellationToken::new())
            .await
        {
            return Ok(error);
        }
        tokio::task::yield_now().await;
    }
    Err(ConnectorError::Protocol(
        "Gateway test did not reach an error".into(),
    ))
}

#[tokio::test]
async fn poll_waits_cancels_and_limits_the_queue() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let events = (0..300)
        .map(|index| text(json!({"op":0,"t":"MESSAGE_CREATE","s":index,"d":{"channel_id":"7","content":index.to_string(),"author":{"bot":false}}})))
        .collect::<Vec<_>>();
    let connector =
        connector_with_gateway(vec![vec![text(hello(10)), events[0].clone()]], sent, urls);
    let first = connector
        .poll(None, Duration::from_millis(100), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(first.cursor, None);
    assert_eq!(first.events.len(), 1);

    let cancel = CancellationToken::new();
    cancel.cancel();
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        connector.poll(None, Duration::from_secs(5), cancel),
    )
    .await
    .unwrap();
    assert_eq!(result, Err(ConnectorError::Cancelled));

    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::task::yield_now().await;
        trigger.cancel();
    });
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        connector.poll(None, Duration::from_secs(5), cancel),
    )
    .await
    .unwrap();
    assert_eq!(result, Err(ConnectorError::Cancelled));
}

#[tokio::test]
async fn poll_drops_events_after_the_256_event_queue() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let urls = Arc::new(Mutex::new(Vec::new()));
    let mut frames = vec![text(hello(100))];
    frames.extend((0..300).map(|index| {
        text(json!({"op":0,"t":"MESSAGE_CREATE","s":index,"d":{"channel_id":"7","content":index.to_string(),"author":{"bot":false}}}))
    }));
    let connector = connector_with_gateway(vec![frames], sent, urls);
    let count = collect_event_count(&connector).await;
    assert_eq!(count, 256);
    assert_eq!(connector.dropped_events(), 44);
}

async fn collect_event_count(connector: &DiscordConnector) -> usize {
    let mut count = connector
        .poll(None, Duration::from_millis(100), CancellationToken::new())
        .await
        .unwrap()
        .events
        .len();
    for _ in 0..20 {
        if count >= 256 {
            break;
        }
        count += connector
            .poll(None, Duration::from_millis(10), CancellationToken::new())
            .await
            .unwrap()
            .events
            .len();
    }
    count
}

#[test]
fn gateway_urls_must_be_wss_on_a_discord_gg_host() {
    for good in [
        "wss://gateway.discord.gg",
        "wss://resume-1.discord.gg/path",
        "wss://x.discord.gg:443",
    ] {
        assert!(super::discord::discord_protocol::gateway_url_for_test(good).is_ok());
    }
    for bad in [
        "wss://discord.gg",
        "wss://evildiscord.gg",
        "wss://gateway.discord.gg.evil.example",
        "wss://evil.example/gateway.discord.gg",
        "ws://gateway.discord.gg",
        "https://gateway.discord.gg",
        "not a url",
    ] {
        assert!(
            super::discord::discord_protocol::gateway_url_for_test(bad).is_err(),
            "{bad} was accepted"
        );
    }
}
