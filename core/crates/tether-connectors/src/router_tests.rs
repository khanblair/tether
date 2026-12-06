use std::collections::HashSet;

use super::{
    ChatId, HELP_TEXT, Inbound, LinkedChats, Outbound, Pairing, PendingApprovalInfo, RouteAction,
    Router,
};

const NOW: u64 = 1_000_000;

struct Links(HashSet<ChatId>);

impl LinkedChats for Links {
    fn is_linked(&self, chat: &ChatId) -> bool {
        self.0.contains(chat)
    }
}

fn linked(chat: &str) -> Links {
    Links([ChatId(chat.into())].into_iter().collect())
}

fn message(chat: &str, private: bool, text: &str) -> Inbound {
    Inbound::Message {
        chat: ChatId(chat.into()),
        private,
        text: text.into(),
    }
}

fn action(chat: &str, data: &str) -> Inbound {
    Inbound::Action {
        chat: ChatId(chat.into()),
        action_id: "action-id".into(),
        data: data.into(),
    }
}

fn no_actions(actions: &[RouteAction]) {
    assert!(actions.is_empty() || actions == [RouteAction::Ignore]);
}

#[test]
fn unlinked_chat_gets_nothing() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();

    let actions = router.route(
        message("unlinked", true, "/status"),
        &Links(HashSet::new()),
        &mut pairing,
        NOW,
    );

    no_actions(&actions);
}

#[test]
fn group_chat_gets_nothing_even_with_the_right_code() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let code = pairing.new_code(NOW).unwrap();

    let actions = router.route(
        message("group", false, &format!("/pair {code}")),
        &Links(HashSet::new()),
        &mut pairing,
        NOW,
    );

    no_actions(&actions);
}

#[test]
fn every_command_in_the_table_routes_to_its_action() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let links = linked("chat");

    assert!(matches!(
        router.route(message("chat", true, " /HELP "), &links, &mut pairing, NOW)[..],
        [RouteAction::Reply(Outbound { .. })]
    ));
    assert!(matches!(
        router.route(
            message("chat", true, "/projects"),
            &links,
            &mut pairing,
            NOW
        )[..],
        [RouteAction::ListProjects { .. }]
    ));
    assert!(matches!(
        router.route(message("chat", true, "/status"), &links, &mut pairing, NOW)[..],
        [RouteAction::Status { .. }]
    ));
    assert!(matches!(
        router.route(message("chat", true, "/stop"), &links, &mut pairing, NOW)[..],
        [RouteAction::Stop { .. }]
    ));
}

#[test]
fn run_accepts_a_project_name_and_number() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let links = linked("chat");

    let named = router.route(
        message("chat", true, "/run Demo fix the failing test"),
        &links,
        &mut pairing,
        NOW,
    );
    let numbered = router.route(
        message("chat", true, "/run 2 inspect logs"),
        &links,
        &mut pairing,
        NOW,
    );

    assert!(matches!(
        named[..],
        [RouteAction::StartTask { ref project, ref task, .. }] if project == "Demo" && task == "fix the failing test"
    ));
    assert!(matches!(
        numbered[..],
        [RouteAction::StartTask { ref project, ref task, .. }] if project == "2" && task == "inspect logs"
    ));
}

#[test]
fn empty_run_task_is_refused_with_help_text() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let actions = router.route(
        message("chat", true, "/run Demo"),
        &linked("chat"),
        &mut pairing,
        NOW,
    );

    assert!(matches!(
        actions[..],
        [RouteAction::Reply(Outbound { ref text, .. })] if text == HELP_TEXT
    ));
}

#[test]
fn unknown_text_from_a_linked_chat_gets_the_help_text() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let actions = router.route(
        message("chat", true, "hello"),
        &linked("chat"),
        &mut pairing,
        NOW,
    );

    assert!(matches!(
        actions[..],
        [RouteAction::Reply(Outbound { ref text, .. })] if text == HELP_TEXT
    ));
}

#[test]
fn callback_token_works_once() {
    let mut router = Router::new();
    let request = PendingApprovalInfo {
        chat: ChatId("chat".into()),
        title: "Run tests".into(),
        tool: "shell".into(),
        target: "cargo test".into(),
        session_id: "session-id".into(),
        call_id: "call-id".into(),
        expires_at_ms: NOW + 1000,
    };
    let (token, message) = router.register_approval(request).unwrap();
    assert_eq!(message.buttons.len(), 2);

    let mut pairing = Pairing::default();
    let links = linked("chat");
    assert_eq!(
        router.route(
            action("chat", &format!("ok:{token}")),
            &links,
            &mut pairing,
            NOW,
        ),
        vec![RouteAction::Approve {
            token: token.clone()
        }]
    );
    assert_eq!(
        router.route(
            action("chat", &format!("ok:{token}")),
            &links,
            &mut pairing,
            NOW
        ),
        vec![RouteAction::Ignore]
    );
}

#[test]
fn callback_token_from_another_chat_does_not_resolve() {
    let mut router = Router::new();
    let (token, _) = router
        .register_approval(PendingApprovalInfo {
            chat: ChatId("owner".into()),
            title: "Title".into(),
            tool: "tool".into(),
            target: "target".into(),
            session_id: "session-id".into(),
            call_id: "call-id".into(),
            expires_at_ms: NOW + 1000,
        })
        .unwrap();
    let mut pairing = Pairing::default();

    assert_eq!(
        router.route(
            action("other", &format!("no:{token}")),
            &linked("other"),
            &mut pairing,
            NOW,
        ),
        vec![RouteAction::Ignore]
    );
}

#[test]
fn twenty_first_event_is_dropped_and_the_next_window_accepts_an_event() {
    let mut router = Router::new();
    let mut pairing = Pairing::default();
    let links = linked("chat");

    for _ in 0..20 {
        assert!(matches!(
            router.route(message("chat", true, "/status"), &links, &mut pairing, NOW)[..],
            [RouteAction::Status { .. }]
        ));
    }
    assert_eq!(
        router.route(
            message("chat", true, "/status"),
            &links,
            &mut pairing,
            NOW + 59_999
        ),
        vec![RouteAction::Ignore]
    );
    assert!(matches!(
        router.route(
            message("chat", true, "/status"),
            &links,
            &mut pairing,
            NOW + 60_001,
        )[..],
        [RouteAction::Status { .. }]
    ));
}

#[test]
fn button_data_does_not_contain_session_or_call_ids() {
    let mut router = Router::new();
    let (_, message) = router
        .register_approval(PendingApprovalInfo {
            chat: ChatId("chat".into()),
            title: "Title".into(),
            tool: "tool".into(),
            target: "target".into(),
            session_id: "session-secret".into(),
            call_id: "call-secret".into(),
            expires_at_ms: NOW + 1000,
        })
        .unwrap();

    let joined = message
        .buttons
        .iter()
        .map(|button| button.data.as_str())
        .collect::<String>();
    assert!(!message.text.contains("session-secret"));
    assert!(!message.text.contains("call-secret"));
    assert!(!joined.contains("session-secret"));
    assert!(!joined.contains("call-secret"));
}
