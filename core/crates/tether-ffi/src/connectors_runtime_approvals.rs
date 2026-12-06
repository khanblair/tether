use super::connectors_runtime_support::{
    RecoverMutex, cut_chars, expire_expired, expire_pending_where, now_ms_u64,
};
#[allow(clippy::wildcard_imports)]
use super::*;

#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI exported methods receive owned values"
)]
impl ConnectorRuntime {
    #[expect(
        clippy::too_many_arguments,
        reason = "The approval display has five app fields"
    )]
    pub fn announce_approval(
        &self,
        session_title: String,
        tool: String,
        target: String,
        session_id: String,
        tool_call_id: String,
    ) -> String {
        let mut state = self.state.lock_or_recover();
        expire_expired(&mut state, now_ms_u64());
        let links = {
            let store = self.store.lock_or_recover();
            store.list_links(self.kind.id()).unwrap_or_default()
        };
        let request = ApprovalRequest {
            chat_id: "",
            session_title: &session_title,
            tool: &tool,
            target: &target,
            session_id: &session_id,
            tool_call_id: &tool_call_id,
            now: now_ms_u64(),
        };
        let mut messages = Vec::new();
        let mut first_token = String::new();
        for link in links {
            let request = ApprovalRequest {
                chat_id: &link.chat_id,
                ..request
            };
            self.add_approval_for_chat(&mut state, &request, &mut first_token, &mut messages);
        }
        drop(state);
        self.send_approval_messages(messages);
        first_token
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Sibling approvals are removed while the state guard is held"
    )]
    pub fn resolve_approval(&self, token: String) -> Option<ApprovalTargetView> {
        let mut state = self.state.lock_or_recover();
        expire_expired(&mut state, now_ms_u64());
        let target = state
            .pending
            .remove(&token)
            .map(|pending| ApprovalTargetView {
                session_id: pending.session_id,
                tool_call_id: pending.tool_call_id,
            });
        state.router.expire_approval(&token);
        if let Some(target) = &target {
            expire_pending_where(&mut state, |pending| {
                pending.session_id == target.session_id
                    && pending.tool_call_id == target.tool_call_id
            });
        }
        target
    }

    pub fn expire_session_approvals(&self, session_id: String) {
        let mut state = self.state.lock_or_recover();
        expire_pending_where(&mut state, |pending| pending.session_id == session_id);
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Each matching chat message is edited inside one runtime task"
    )]
    pub fn answered_in_app(&self, session_id: String, tool_call_id: String, approved: bool) {
        let approvals = self.take_answered_approvals(&session_id, &tool_call_id);
        let Ok(connector) = self.current_connector() else {
            return;
        };
        let answer = if approved {
            "Answered in the app: Approved"
        } else {
            "Answered in the app: Denied"
        };
        self.runtime.block_on(async {
            for (message_ref, sent_text) in approvals {
                self.edit_message(&connector, message_ref, &sent_text, answer)
                    .await;
            }
        });
    }

    pub fn pending_approvals(&self) -> Vec<ConnectorPendingApprovalView> {
        let mut state = self.state.lock_or_recover();
        expire_expired(&mut state, now_ms_u64());
        let mut approvals = state
            .pending
            .values()
            .map(|pending| ConnectorPendingApprovalView {
                title: pending.title.clone(),
                tool: pending.tool.clone(),
            })
            .collect::<Vec<_>>();
        approvals.sort_by(|left, right| {
            left.title
                .cmp(&right.title)
                .then_with(|| left.tool.cmp(&right.tool))
        });
        approvals
    }

    pub fn announce_result(&self, session_title: String, status: String, last_reply: String) {
        let links = {
            let store = self.store.lock_or_recover();
            store.list_links(self.kind.id()).unwrap_or_default()
        };
        let last_reply = cut_chars(&last_reply, 500);
        let text = format!("{session_title}\nStatus: {status}\n{last_reply}");
        self.send_messages_to_links(links, &text);
    }
}

impl ConnectorRuntime {
    fn take_answered_approvals(
        &self,
        session_id: &str,
        tool_call_id: &str,
    ) -> Vec<(Option<MessageRef>, String)> {
        let mut state = self.state.lock_or_recover();
        let tokens = state
            .pending
            .iter()
            .filter(|(_, pending)| {
                pending.session_id == session_id && pending.tool_call_id == tool_call_id
            })
            .map(|(token, _)| token.clone())
            .collect::<Vec<_>>();
        tokens
            .into_iter()
            .filter_map(|token| {
                let pending = state.pending.remove(&token)?;
                state.router.expire_approval(&token);
                Some((pending.message_ref, pending.sent_text))
            })
            .collect()
    }

    async fn edit_message(
        &self,
        connector: &Arc<dyn ChatConnector>,
        message_ref: Option<MessageRef>,
        sent_text: &str,
        answer: &str,
    ) {
        let Some(message_ref) = message_ref else {
            return;
        };
        let text = self.redact_and_cut(&format!("{sent_text}\n\n{answer}"));
        drop(connector.edit(&message_ref, &text).await);
    }

    pub(super) async fn edit_approval_answer(
        &self,
        connector: &Arc<dyn ChatConnector>,
        token: &str,
        answer: &str,
    ) {
        let approval = {
            let state = self.state.lock_or_recover();
            state
                .pending
                .get(token)
                .map(|pending| (pending.message_ref.clone(), pending.sent_text.clone()))
        };
        let Some((message_ref, sent_text)) = approval else {
            return;
        };
        self.edit_message(connector, message_ref, &sent_text, answer)
            .await;
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Approval sends must update or expire each pending entry"
    )]
    fn send_approval_messages(&self, messages: Vec<ApprovalMessage>) {
        let Ok(connector) = self.current_connector() else {
            for message in messages {
                self.expire_approval(&message.token);
            }
            return;
        };
        self.runtime.block_on(async {
            for approval in messages {
                let sent_text = approval.message.text.clone();
                match connector.send(approval.message).await {
                    Ok(message_ref) => {
                        self.mark_approval_sent(&approval.token, message_ref, sent_text);
                    }
                    Err(_) => self.expire_approval(&approval.token),
                }
            }
        });
    }

    fn mark_approval_sent(&self, token: &str, message_ref: MessageRef, sent_text: String) {
        let mut state = self.state.lock_or_recover();
        if let Some(pending) = state.pending.get_mut(token) {
            debug_assert_eq!(pending.chat, message_ref.chat);
            pending.message_ref = Some(message_ref);
            pending.sent_text = sent_text;
        }
    }

    fn expire_approval(&self, token: &str) {
        let mut state = self.state.lock_or_recover();
        state.pending.remove(token);
        state.router.expire_approval(token);
    }
}
