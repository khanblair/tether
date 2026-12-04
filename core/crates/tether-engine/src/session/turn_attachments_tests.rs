use super::*;
use tether_types::{Message, MessageId, ModelCaps, ModelInfo, Provider, Role, SessionId};

fn history() -> Vec<Message> {
    (0..4)
        .map(|index| Message {
            id: MessageId::new(format!("message-{index}")),
            session_id: SessionId::new("session"),
            role: Role::User,
            seq: index,
            created_at_ms: 0,
            rewound: false,
            parts: vec![
                MessagePart::Text {
                    text: format!("turn {index}"),
                },
                MessagePart::ImageRef {
                    blob_hash: format!("image-{index}"),
                    media_type: "image/png".into(),
                },
            ],
        })
        .collect()
}

#[test]
fn text_only_model_omits_all_historical_images_without_changing_history() {
    let saved = history();
    let original = saved.clone();
    let request = SessionActor::prepare_messages(&saved, Support::No);

    assert_eq!(saved, original);
    assert_eq!(request.len(), saved.len());
    for message in request {
        assert!(
            message
                .parts
                .iter()
                .all(|part| !matches!(part, MessagePart::ImageRef { .. }))
        );
        assert!(message.parts.iter().any(|part| matches!(part, MessagePart::Text { text } if text == "[image omitted: this model cannot read images]")));
    }
}

#[test]
fn image_capable_model_keeps_newest_three_images() {
    let saved = history();
    let request = SessionActor::prepare_messages(&saved, Support::Yes);
    let images: Vec<_> = request
        .iter()
        .flat_map(|message| &message.parts)
        .filter_map(|part| match part {
            MessagePart::ImageRef { blob_hash, .. } => Some(blob_hash.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(images, ["image-1", "image-2", "image-3"]);
    assert!(
        matches!(&request[0].parts[1], MessagePart::Text { text } if text == "[image omitted to save context]")
    );
    assert_eq!(saved, history());
}

#[test]
fn text_only_catalog_model_does_not_load_saved_images() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, id) = crate::session_tests::seeded_store(&dir.path().join("sessions.db"));
    store
        .replace_models(
            Provider::Anthropic,
            &[ModelInfo {
                provider: Provider::Anthropic,
                id: "test-model".into(),
                display_name: "Text only".into(),
                context_window: None,
                max_output_tokens: None,
                price: None,
                caps: ModelCaps {
                    images: Support::No,
                    ..ModelCaps::UNKNOWN
                },
            }],
            1,
        )
        .unwrap();
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let (actor, _handle) = SessionActor::new(
        store,
        &id,
        crate::provider_for(Provider::Anthropic, "test-key").unwrap(),
        std::sync::Arc::new(crate::session_tests::Recorder(sender)),
    )
    .unwrap();

    let options = actor.request_options(&history()).unwrap();
    assert_eq!(options.supports_images, Support::No);
    assert!(options.image_data.is_empty());
}
