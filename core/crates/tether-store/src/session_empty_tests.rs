use tether_types::{MessagePart, ModelRef, PermissionMode, Provider, Role, SessionStatus};

use crate::{Store, StoreError};

fn model(provider: Provider, model_id: &str) -> ModelRef {
    ModelRef {
        provider,
        model_id: model_id.into(),
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The fixture covers every empty-session exclusion in one store test."
)]
fn find_empty_session_filters_scope_state_and_messages() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let other = store.create_project("Other", 1).unwrap();
    let oldest = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "oldest"),
            PermissionMode::Ask,
            10,
        )
        .unwrap();
    let newest = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "newest"),
            PermissionMode::Ask,
            20,
        )
        .unwrap();
    let messaged = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "user"),
            PermissionMode::Ask,
            30,
        )
        .unwrap();
    let rewound = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "rewound"),
            PermissionMode::Ask,
            40,
        )
        .unwrap();
    let system_note = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "note"),
            PermissionMode::Ask,
            50,
        )
        .unwrap();
    let archived = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "archived"),
            PermissionMode::Ask,
            60,
        )
        .unwrap();
    let pinned = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "pinned"),
            PermissionMode::Ask,
            70,
        )
        .unwrap();
    let other_session = store
        .create_session(
            &other.id,
            &model(Provider::Anthropic, "other"),
            PermissionMode::Ask,
            80,
        )
        .unwrap();

    store
        .append_message(
            &messaged.id,
            Role::User,
            &[MessagePart::Text {
                text: "message".into(),
            }],
            31,
        )
        .unwrap();
    let rewound_message = store
        .append_message(
            &rewound.id,
            Role::Assistant,
            &[MessagePart::Text {
                text: "rewound".into(),
            }],
            41,
        )
        .unwrap();
    store
        .conn
        .execute(
            "UPDATE messages SET rewound = 1 WHERE id = ?1",
            [rewound_message.id.as_str()],
        )
        .unwrap();
    store
        .append_message(
            &system_note.id,
            Role::SystemNote,
            &[MessagePart::Text {
                text: "note".into(),
            }],
            51,
        )
        .unwrap();
    store.set_session_archived(&archived.id, true).unwrap();
    store.set_session_pinned(&pinned.id, true).unwrap();

    assert_eq!(
        store.find_empty_session(&project.id, &[]).unwrap(),
        Some(newest.id.clone())
    );
    assert_eq!(
        store
            .find_empty_session(&project.id, std::slice::from_ref(&newest.id))
            .unwrap(),
        Some(oldest.id.clone())
    );
    assert_eq!(
        store.find_empty_session(&other.id, &[]).unwrap(),
        Some(other_session.id)
    );
    assert_eq!(
        store
            .find_empty_session(&project.id, &[oldest.id, newest.id])
            .unwrap(),
        None
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The fixture covers reuse updates, races, missing ids, and Bypass."
)]
fn reuse_empty_session_resets_saved_settings() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let session = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "old"),
            PermissionMode::Ask,
            10,
        )
        .unwrap();
    store
        .set_session_reasoning(&session.id, Some(tether_types::ReasoningEffort::High), 11)
        .unwrap();
    store
        .set_session_web_search(&session.id, false, 12)
        .unwrap();
    store
        .set_session_status(&session.id, SessionStatus::Failed, 13)
        .unwrap();

    let reused = store
        .reuse_empty_session(
            &session.id,
            &model(Provider::Gemini, "new"),
            PermissionMode::Auto,
            42,
        )
        .unwrap()
        .unwrap();
    assert_eq!(reused.provider, Provider::Gemini);
    assert_eq!(reused.model_id, "new");
    assert_eq!(reused.mode, PermissionMode::Auto);
    assert_eq!(reused.status, SessionStatus::Idle);
    assert_eq!(reused.reasoning_effort, None);
    assert!(reused.web_search);
    assert_eq!(reused.updated_at, 42);

    let messaged = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "messaged"),
            PermissionMode::Ask,
            50,
        )
        .unwrap();
    store
        .append_message(
            &messaged.id,
            Role::Tool,
            &[MessagePart::Text {
                text: "result".into(),
            }],
            51,
        )
        .unwrap();
    assert_eq!(
        store
            .reuse_empty_session(
                &messaged.id,
                &model(Provider::OpenAi, "other"),
                PermissionMode::Ask,
                52,
            )
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .reuse_empty_session(
                &tether_types::SessionId::new("missing"),
                &model(Provider::OpenAi, "other"),
                PermissionMode::Ask,
                52,
            )
            .unwrap(),
        None
    );
    assert!(matches!(
        store.reuse_empty_session(
            &session.id,
            &model(Provider::OpenAi, "other"),
            PermissionMode::Bypass,
            52,
        ),
        Err(StoreError::BypassNeedsConfirmation)
    ));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The fixture covers age, pin, message, and archive filtering together."
)]
fn empty_session_ids_apply_age_pin_message_and_archive_rules() {
    let mut store = Store::open_in_memory().unwrap();
    let project = store.create_project("Project", 1).unwrap();
    let oldest = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "oldest"),
            PermissionMode::Ask,
            10,
        )
        .unwrap();
    let archived = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "archived"),
            PermissionMode::Ask,
            20,
        )
        .unwrap();
    let pinned = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "pinned"),
            PermissionMode::Ask,
            30,
        )
        .unwrap();
    let messaged = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "messaged"),
            PermissionMode::Ask,
            40,
        )
        .unwrap();
    let boundary = store
        .create_session(
            &project.id,
            &model(Provider::Anthropic, "boundary"),
            PermissionMode::Ask,
            50,
        )
        .unwrap();

    store.set_session_archived(&archived.id, true).unwrap();
    store.set_session_pinned(&pinned.id, true).unwrap();
    store
        .append_message(
            &messaged.id,
            Role::SystemNote,
            &[MessagePart::Text {
                text: "kept".into(),
            }],
            41,
        )
        .unwrap();

    assert_eq!(
        store.empty_session_ids(50).unwrap(),
        vec![oldest.id, archived.id]
    );
    assert!(store.empty_session_ids(51).unwrap().contains(&boundary.id));
}
