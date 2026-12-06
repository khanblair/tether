use super::connectors_runtime_support::{
    RecoverMutex, cut_chars, expire_expired, expire_pending_where, now_ms_u64,
};
#[allow(clippy::wildcard_imports)]
use super::*;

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
            store.list_links(CONNECTOR_ID).unwrap_or_default()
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
        self.send_messages(messages);
        first_token
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Sibling approvals are removed while the state guard is held"
    )]
    pub fn resolve_approval(&self, token: String) -> Option<ApprovalTargetView> {
        let mut state = self.state.lock_or_recover();
        expire_expired(&mut state, now_ms_u64());
        let target = state.pending.remove(&token).map(|pending| pending.target);
        state.router.expire_approval(&token);
        if let Some(target) = &target {
            expire_pending_where(&mut state, |pending| {
                pending.target.session_id == target.session_id
                    && pending.target.tool_call_id == target.tool_call_id
            });
        }
        target
    }

    pub fn expire_session_approvals(&self, session_id: String) {
        let mut state = self.state.lock_or_recover();
        expire_pending_where(&mut state, |pending| {
            pending.target.session_id == session_id
        });
    }

    pub fn announce_result(&self, session_title: String, status: String, last_reply: String) {
        let links = {
            let store = self.store.lock_or_recover();
            store.list_links(CONNECTOR_ID).unwrap_or_default()
        };
        let last_reply = cut_chars(&last_reply, 500);
        let text = format!("{session_title}\nStatus: {status}\n{last_reply}");
        self.send_messages_to_links(links, &text);
    }
}
