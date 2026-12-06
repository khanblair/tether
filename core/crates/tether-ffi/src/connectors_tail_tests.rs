use super::*;

#[test]
fn approval_text_has_buttons_without_session_identifiers() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);

    let token = runtime.announce_approval(
        "Session title".into(),
        "write_file".into(),
        "src/lib.rs".into(),
        "session-1".into(),
        "call-1".into(),
    );
    let sent_messages = fake.sends();
    let sent = &sent_messages.last().unwrap().text;
    let buttons = &sent_messages.last().unwrap().buttons;

    assert!(sent.contains("write_file"));
    assert!(sent.contains("src/lib.rs"));
    assert!(!sent.contains("session-1"));
    assert!(!sent.contains("call-1"));
    assert!(
        buttons
            .iter()
            .any(|button| button.data == format!("ok:{token}"))
    );
    assert!(
        buttons
            .iter()
            .any(|button| button.data == format!("no:{token}"))
    );
}

#[test]
fn an_approve_callback_edits_the_message_and_returns_the_action() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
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

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(result.actions, vec![ConnectorActionView::Approve { token }]);
    assert_eq!(
        fake.edits().last().unwrap().1,
        format!("{sent_text}\n\nApproved")
    );
}

#[test]
fn an_approval_ack_precedes_edit_even_when_ack_fails() {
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
    fake.fail_acks();
    fake.push_batch(PollBatch {
        events: vec![Inbound::Action {
            chat: ChatId("chat-1".into()),
            action_id: "callback-1".into(),
            data: format!("ok:{token}"),
        }],
        cursor: None,
    });

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(result.actions, vec![ConnectorActionView::Approve { token }]);
    assert_eq!(fake.calls(), vec!["ack", "edit"]);
    assert_eq!(fake.edits().len(), 1);
}

#[test]
fn a_deny_callback_edits_the_message_with_denied() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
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
            data: format!("no:{token}"),
        }],
        cursor: None,
    });

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(result.actions, vec![ConnectorActionView::Deny { token }]);
    assert_eq!(
        fake.edits().last().unwrap().1,
        format!("{sent_text}\n\nDenied")
    );
}

#[test]
fn an_edit_failure_does_not_drop_the_approval_action() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );
    fake.fail_edits();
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
}

#[test]
fn answered_in_app_edits_all_chats_and_rejects_stale_tokens() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let code = runtime.start_pairing().unwrap();
    pair_chat(&runtime, &fake, "chat-2", &code);
    let first_token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );
    let sent_text = fake.sends().last().unwrap().text.clone();

    runtime.answered_in_app("session-1".into(), "call-1".into(), true);

    let edits = fake.edits();
    assert_eq!(edits.len(), 2);
    assert!(
        edits
            .iter()
            .all(|(_, text)| { text == &format!("{sent_text}\n\nAnswered in the app: Approved") })
    );
    assert_eq!(runtime.pending_approvals(), Vec::new());

    fake.push_batch(PollBatch {
        events: vec![Inbound::Action {
            chat: ChatId("chat-1".into()),
            action_id: "callback-2".into(),
            data: format!("ok:{first_token}"),
        }],
        cursor: None,
    });
    assert_eq!(runtime.poll_once(0).unwrap().actions, Vec::new());
}

#[test]
fn pending_approvals_lists_live_redacted_titles_and_tools() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    runtime.announce_approval(
        "Live session".into(),
        "write_file".into(),
        "target".into(),
        "session-live".into(),
        "call-live".into(),
    );
    runtime.announce_approval(
        "Old session".into(),
        "run_command".into(),
        "target".into(),
        "session-old".into(),
        "call-old".into(),
    );
    runtime
        .state
        .lock_or_recover()
        .pending
        .values_mut()
        .find(|pending| pending.session_id == "session-old")
        .unwrap()
        .expires_at_ms = 0;

    assert_eq!(
        runtime.pending_approvals(),
        vec![ConnectorPendingApprovalView {
            title: "Live session".into(),
            tool: "write_file".into(),
        }]
    );
}

#[test]
fn a_failed_approval_send_expires_its_token_and_pending_entry() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    fake.fail_sends();

    let token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );

    assert_eq!(runtime.pending_approvals(), Vec::new());
    fake.push_batch(PollBatch {
        events: vec![Inbound::Action {
            chat: ChatId("chat-1".into()),
            action_id: "callback-1".into(),
            data: format!("ok:{token}"),
        }],
        cursor: None,
    });
    assert_eq!(runtime.poll_once(0).unwrap().actions, Vec::new());
}

#[test]
fn resolving_an_approval_returns_its_ids_once() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );

    assert_eq!(
        runtime.resolve_approval(token.clone()),
        Some(ApprovalTargetView {
            session_id: "session-1".into(),
            tool_call_id: "call-1".into(),
        })
    );
    assert_eq!(runtime.resolve_approval(token), None);
}

#[test]
fn failed_replies_and_acks_keep_actions_and_advance_cursor() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );
    fake.fail_sends();
    fake.fail_acks();
    fake.push_batch(PollBatch {
        events: vec![
            message("chat-1", "/help"),
            Inbound::Action {
                chat: ChatId("chat-1".into()),
                action_id: "callback-1".into(),
                data: format!("ok:{token}"),
            },
        ],
        cursor: Some("cursor-2".into()),
    });

    let result = runtime.poll_once(0).unwrap();

    assert_eq!(
        result.actions,
        vec![ConnectorActionView::Approve {
            token: token.clone()
        }]
    );
    assert_eq!(
        runtime.state.lock_or_recover().cursor.as_deref(),
        Some("cursor-2")
    );
}

#[test]
fn resolving_one_chat_expires_the_sibling_approval() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let code = runtime.start_pairing().unwrap();
    pair_chat(&runtime, &fake, "chat-2", &code);

    let first_token = runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-1".into(),
        "call-1".into(),
    );
    let second_token = fake
        .sends()
        .last()
        .unwrap()
        .buttons
        .iter()
        .find_map(|button| button.data.strip_prefix("ok:"))
        .unwrap()
        .to_owned();

    assert_ne!(first_token, second_token);
    assert!(runtime.resolve_approval(first_token).is_some());
    assert_eq!(runtime.resolve_approval(second_token), None);
}

#[test]
fn expiring_one_session_keeps_another_session_approval() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let first = runtime.announce_approval(
        "Session A".into(),
        "tool".into(),
        "target".into(),
        "session-a".into(),
        "call-a".into(),
    );
    let second = runtime.announce_approval(
        "Session B".into(),
        "tool".into(),
        "target".into(),
        "session-b".into(),
        "call-b".into(),
    );

    runtime.expire_session_approvals("session-a".into());

    assert_eq!(runtime.resolve_approval(first), None);
    assert!(runtime.resolve_approval(second).is_some());
}

#[test]
fn announcing_an_approval_drops_entries_past_their_expiry() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let (expired_token, _) = {
        let mut state = runtime.state.lock_or_recover();
        let (token, message) = state
            .router
            .register_approval(PendingApprovalInfo {
                chat: ChatId("chat-1".into()),
                title: "Expired".into(),
                tool: "tool".into(),
                target: "target".into(),
                session_id: "session-old".into(),
                call_id: "call-old".into(),
                expires_at_ms: 0,
            })
            .unwrap();
        state.pending.insert(
            token.clone(),
            PendingApproval {
                chat: ChatId("chat-1".into()),
                message_ref: None,
                sent_text: "Expired\ntool\ntarget".into(),
                title: "Expired".into(),
                tool: "tool".into(),
                session_id: "session-old".into(),
                tool_call_id: "call-old".into(),
                expires_at_ms: 0,
            },
        );
        (token, message)
    };

    runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "target".into(),
        "session-new".into(),
        "call-new".into(),
    );

    assert!(
        !runtime
            .state
            .lock_or_recover()
            .pending
            .contains_key(&expired_token)
    );
}

#[test]
fn outbound_text_redacts_secrets_and_cuts_long_replies() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let dir = tempfile::tempdir().unwrap();
    let vault = SecretVault::new(
        dir.path().join("secrets").to_string_lossy().into_owned(),
        Arc::new(TestPlatform),
    );
    vault
        .put("connector-telegram-token", "private-target-value")
        .unwrap();
    let runtime = ConnectorRuntime::with_connector_for_test(
        &dir.path().join("tether.db").to_string_lossy(),
        Arc::clone(&vault),
        fake.clone(),
    )
    .unwrap();
    pair(&runtime, &fake);

    runtime.announce_approval(
        "Session".into(),
        "tool".into(),
        "private-target-value".into(),
        "session-1".into(),
        "call-1".into(),
    );
    let sent = fake.sends().last().unwrap().text.clone();
    assert!(!sent.contains("private-target-value"));

    runtime.announce_result("Session".into(), "completed".into(), "x".repeat(5_000));
    let sent_messages = fake.sends();
    assert!(sent_messages.last().unwrap().text.chars().count() <= 3_500);
}

#[test]
fn result_replies_include_only_the_first_500_reply_characters() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);

    let reply = format!("{}Y", "x".repeat(500));
    runtime.announce_result("Session".into(), "completed".into(), reply);

    let sent = fake.sends().last().unwrap().text.clone();
    assert!(!sent.ends_with('Y'));
    assert!(sent.ends_with(&"x".repeat(500)));
}

#[test]
fn announcing_a_result_does_not_expire_another_session_approval() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    let token = runtime.announce_approval(
        "Session B".into(),
        "tool".into(),
        "target".into(),
        "session-b".into(),
        "call-b".into(),
    );

    runtime.announce_result("Session A".into(), "completed".into(), "done".into());

    assert!(runtime.resolve_approval(token).is_some());
}

#[test]
fn conflict_stops_polling_and_sets_a_plain_error() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.push_error(ConnectorError::Conflict);
    let (_dir, _vault, runtime) = runtime(fake);

    assert!(matches!(
        runtime.poll_once(0),
        Err(ConnectorRuntimeError::Conflict)
    ));
    assert_eq!(
        runtime.status().last_error.as_deref(),
        Some("Another program is using this bot")
    );
    assert_eq!(
        runtime.status().last_error_kind,
        Some(ConnectorErrorKindView::Conflict)
    );
}

#[test]
fn status_maps_bad_token_to_a_typed_error_kind() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.push_error(ConnectorError::InvalidCredentials);
    let (_dir, _vault, runtime) = runtime(fake);

    assert!(matches!(
        runtime.poll_once(0),
        Err(ConnectorRuntimeError::InvalidCredentials)
    ));
    assert_eq!(
        runtime.status().last_error_kind,
        Some(ConnectorErrorKindView::BadToken)
    );
}

#[test]
fn status_maps_offline_to_a_typed_error_kind() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.push_error(ConnectorError::Offline);
    let (_dir, _vault, runtime) = runtime(fake);

    runtime.poll_once(0).unwrap();

    assert_eq!(
        runtime.status().last_error_kind,
        Some(ConnectorErrorKindView::NoNetwork)
    );
}

#[test]
fn status_maps_other_connector_errors_to_other() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.push_error(ConnectorError::Protocol("bad response".into()));
    let (_dir, _vault, runtime) = runtime(fake);

    runtime.poll_once(0).unwrap();

    assert_eq!(
        runtime.status().last_error_kind,
        Some(ConnectorErrorKindView::Other)
    );
}

#[test]
fn cancel_poll_unblocks_a_waiting_connector() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.block_poll.store(true, Ordering::Release);
    let (_dir, _vault, runtime) = runtime(fake.clone());
    let thread_runtime = Arc::clone(&runtime);
    let handle = std::thread::spawn(move || thread_runtime.poll_once(50_000));
    while !fake.poll_started.load(Ordering::Acquire) {
        std::thread::yield_now();
    }

    runtime.cancel_poll();
    assert!(matches!(
        handle.join().unwrap(),
        Err(ConnectorRuntimeError::Cancelled)
    ));
}

#[test]
fn clearing_the_connector_cancels_a_waiting_poll() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.block_poll.store(true, Ordering::Release);
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    let thread_runtime = Arc::clone(&runtime);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(thread_runtime.poll_once(50_000)));
    while !fake.poll_started.load(Ordering::Acquire) {
        std::thread::yield_now();
    }

    runtime.clear().unwrap();

    let result = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the waiting poll should end after clear");
    assert!(matches!(result, Err(ConnectorRuntimeError::Cancelled)));
}

#[test]
fn a_batch_without_a_cursor_keeps_the_last_cursor() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    fake.push_batch(PollBatch {
        events: Vec::new(),
        cursor: Some("10".into()),
    });
    fake.push_batch(PollBatch {
        events: Vec::new(),
        cursor: None,
    });

    runtime.poll_once(0).unwrap();
    runtime.poll_once(0).unwrap();
    runtime.poll_once(0).unwrap();

    assert_eq!(
        fake.cursors(),
        vec![None, Some("10".to_owned()), Some("10".to_owned())]
    );
}

#[test]
fn a_saved_token_is_redacted_from_later_replies() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    runtime.save_token(TOKEN.into()).unwrap();

    runtime
        .send_text("chat-1".into(), format!("the token is {TOKEN}"))
        .unwrap();

    let sent = fake.sends().last().unwrap().text.clone();
    assert!(!sent.contains(TOKEN));
}

#[test]
fn an_expired_pairing_window_is_not_shown() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    runtime.start_pairing().unwrap();
    assert!(runtime.status().pairing_open_until_ms.is_some());

    runtime.state.lock().unwrap().pairing_open_until_ms = Some(1);

    assert_eq!(runtime.status().pairing_open_until_ms, None);
}

#[test]
fn announcing_without_a_connector_leaves_no_pending_entry() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    let (_dir, _vault, runtime) = runtime(Arc::clone(&fake));
    pair(&runtime, &fake);
    {
        let mut state = runtime.state.lock().unwrap();
        state.connector = None;
        state.connector_checked = false;
    }

    let token = runtime.announce_approval(
        "Session".into(),
        "write_file".into(),
        "src/lib.rs".into(),
        "session-1".into(),
        "call-1".into(),
    );

    assert_eq!(runtime.pending_approvals().len(), 0);
    assert!(runtime.resolve_approval(token).is_none());
}

#[test]
fn a_good_poll_clears_the_typed_error_kind() {
    let fake = FakeChat::new(Ok(ConnectorInfo {
        display_name: "@test_bot".into(),
    }));
    fake.push_error(ConnectorError::Offline);
    fake.push_batch(PollBatch {
        events: Vec::new(),
        cursor: None,
    });
    let (_dir, _vault, runtime) = runtime(fake);

    runtime.poll_once(0).unwrap();
    assert!(runtime.status().last_error_kind.is_some());
    runtime.poll_once(0).unwrap();

    let status = runtime.status();
    assert_eq!(status.last_error_kind, None);
    assert_eq!(status.last_error, None);
}

#[test]
fn a_failed_startup_check_sets_the_typed_error_kind() {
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

    runtime.send_text("chat-1".into(), "hello".into()).unwrap();

    assert_eq!(
        runtime.status().last_error_kind,
        Some(ConnectorErrorKindView::NoNetwork)
    );
}
