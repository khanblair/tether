use tokio_util::sync::CancellationToken;

use super::{ChatConnector, ChatId, Inbound, Outbound};

#[test]
fn fake_chat_records_sends_and_returns_scripted_batches() {
    let fake = super::testing::FakeChat::new("fake");
    fake.push_batch(super::PollBatch {
        events: vec![Inbound::Message {
            chat: ChatId("chat".into()),
            private: true,
            text: "hello".into(),
        }],
        cursor: Some("next".into()),
    });

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let batch = runtime
        .block_on(fake.poll(None, std::time::Duration::ZERO, CancellationToken::new()))
        .unwrap();
    assert_eq!(batch.cursor.as_deref(), Some("next"));

    let outbound = Outbound {
        chat: ChatId("chat".into()),
        text: "reply".into(),
        buttons: Vec::new(),
    };
    let _ = runtime.block_on(fake.send(outbound.clone())).unwrap();
    assert_eq!(fake.sends(), vec![outbound]);
}
