use std::path::Path;

use super::connectors_runtime_support::{
    RecoverMutex, StoreLinks, action_view, cut_chars, event_action_id, map_connector_error,
    map_connector_error_kind, now_ms, now_ms_u64, saturating_i64,
};
#[allow(clippy::wildcard_imports)]
use super::*;

impl ConnectorRuntime {
    pub(super) fn build(
        database_path: &str,
        vault: Arc<SecretVault>,
        kind: ConnectorKind,
        connector: Option<Arc<dyn ChatConnector>>,
        factory: ConnectorFactory,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        let store = Store::open(Path::new(database_path))
            .map_err(|_| ConnectorRuntimeError::Unavailable)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .map_err(|_| ConnectorRuntimeError::Unavailable)?;
        let redactor = vault_redactor(&vault);
        Ok(Arc::new(Self {
            store: Mutex::new(store),
            vault,
            kind,
            state: Mutex::new(RuntimeState::new(connector)),
            redactor: Mutex::new(redactor),
            factory,
            runtime,
        }))
    }

    #[cfg(test)]
    pub(super) fn with_connector_for_test(
        database_path: &str,
        vault: Arc<SecretVault>,
        connector: Arc<dyn ChatConnector>,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        Self::with_connector_for_test_kind(ConnectorKind::Telegram, database_path, vault, connector)
    }

    #[cfg(test)]
    pub(super) fn with_connector_for_test_kind(
        kind: ConnectorKind,
        database_path: &str,
        vault: Arc<SecretVault>,
        connector: Arc<dyn ChatConnector>,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        let factory_connector = Arc::clone(&connector);
        let factory: ConnectorFactory = Arc::new(move |_| Ok(Arc::clone(&factory_connector)));
        Self::build(database_path, vault, kind, Some(connector), factory)
    }

    #[cfg(test)]
    pub(super) fn with_factory_for_test(
        kind: ConnectorKind,
        database_path: &str,
        vault: Arc<SecretVault>,
        factory: ConnectorFactory,
    ) -> Result<Arc<Self>, ConnectorRuntimeError> {
        Self::build(database_path, vault, kind, None, factory)
    }

    pub(super) fn connector_for_token(
        &self,
        token: &str,
    ) -> Result<Arc<dyn ChatConnector>, ConnectorRuntimeError> {
        (self.factory)(token).map_err(|error| map_connector_error(&error))
    }

    pub(super) fn add_approval_for_chat(
        &self,
        state: &mut RuntimeState,
        request: &ApprovalRequest<'_>,
        first_token: &mut String,
        messages: &mut Vec<ApprovalMessage>,
    ) {
        let Some((token, message)) = self.register_approval(state, request) else {
            return;
        };
        if first_token.is_empty() {
            first_token.push_str(&token);
        }
        messages.push(ApprovalMessage { token, message });
    }

    fn register_approval(
        &self,
        state: &mut RuntimeState,
        request: &ApprovalRequest<'_>,
    ) -> Option<(String, Outbound)> {
        let title = self.redact_and_cut(request.session_title);
        let tool = self.redact_and_cut(request.tool);
        let target = self.redact_and_cut(request.target);
        let pending = PendingApprovalInfo {
            chat: ChatId(request.chat_id.to_owned()),
            title: title.clone(),
            tool: tool.clone(),
            target,
            session_id: request.session_id.to_owned(),
            call_id: request.tool_call_id.to_owned(),
            expires_at_ms: request.now.saturating_add(APPROVAL_LIFETIME_MS),
        };
        let (token, mut message) = state.router.register_approval(pending)?;
        message.text = self.redact_and_cut(&message.text);
        state.pending.insert(
            token.clone(),
            PendingApproval {
                chat: ChatId(request.chat_id.to_owned()),
                message_ref: None,
                sent_text: message.text.clone(),
                title,
                tool,
                session_id: request.session_id.to_owned(),
                tool_call_id: request.tool_call_id.to_owned(),
                expires_at_ms: request.now.saturating_add(APPROVAL_LIFETIME_MS),
            },
        );
        Some((token, message))
    }

    pub(super) fn ensure_connector(&self) -> Result<Arc<dyn ChatConnector>, ConnectorRuntimeError> {
        let (existing, checked, stopped_error) = {
            let state = self.state.lock_or_recover();
            (
                state.connector.clone(),
                state.connector_checked,
                state.stopped_error.clone(),
            )
        };
        if let Some(error) = stopped_error {
            return Err(error);
        }
        let connector = if let Some(connector) = existing {
            connector
        } else {
            let token = self
                .vault
                .reveal(self.kind.token_reference())
                .map_err(|_| ConnectorRuntimeError::Unavailable)?
                .ok_or(ConnectorRuntimeError::NotConfigured)?;
            (self.factory)(&token).map_err(|error| map_connector_error(&error))?
        };
        if checked {
            return Ok(connector);
        }
        self.check_and_store_connector(connector)
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "Credential checks update status before returning a fatal auth error"
    )]
    fn check_and_store_connector(
        &self,
        connector: Arc<dyn ChatConnector>,
    ) -> Result<Arc<dyn ChatConnector>, ConnectorRuntimeError> {
        let check = self
            .runtime
            .block_on(connector.check(CancellationToken::new()));
        let mut state = self.state.lock_or_recover();
        state.connector = Some(Arc::clone(&connector));
        state.connector_checked = true;
        match check {
            Ok(info) => state.bot_name = Some(info.display_name),
            Err(error) => {
                let mapped = map_connector_error(&error);
                state.last_error = Some(mapped.to_string());
                state.last_error_kind = Some(map_connector_error_kind(&error));
                if matches!(error, ConnectorError::InvalidCredentials) {
                    state.stopped_error = Some(mapped.clone());
                    return Err(mapped);
                }
            }
        }
        Ok(connector)
    }

    pub(super) fn current_connector(
        &self,
    ) -> Result<Arc<dyn ChatConnector>, ConnectorRuntimeError> {
        self.ensure_connector()
    }

    pub(super) fn poll_inputs(&self) -> Result<PollInputs, ConnectorRuntimeError> {
        let connector = self.ensure_connector()?;
        let state = self.state.lock_or_recover();
        if let Some(error) = state.stopped_error.clone() {
            return Err(error);
        }
        Ok((connector, state.cursor.clone(), state.cancel.clone()))
    }

    pub(super) fn finish_batch(
        &self,
        connector: Arc<dyn ChatConnector>,
        batch: tether_connectors::PollBatch,
    ) -> Result<PollResult, ConnectorRuntimeError> {
        let cursor = batch.cursor.clone();
        let actions = self
            .runtime
            .block_on(self.process_events(connector, batch.events))?;
        let mut state = self.state.lock_or_recover();
        if cursor.is_some() {
            state.cursor = cursor;
        }
        state.last_poll_ms = Some(now_ms());
        state.last_error = None;
        state.last_error_kind = None;
        state.backoff_ms = FIRST_BACKOFF_MS;
        Ok(PollResult {
            actions,
            retry_in_ms: 0,
        })
    }

    pub(super) fn handle_poll_error(
        &self,
        error: &ConnectorError,
    ) -> Result<PollResult, ConnectorRuntimeError> {
        let mapped = map_connector_error(error);
        if matches!(error, ConnectorError::Cancelled) {
            return Err(mapped);
        }
        let mut state = self.state.lock_or_recover();
        state.last_error = Some(mapped.to_string());
        state.last_error_kind = Some(map_connector_error_kind(error));
        if matches!(
            error,
            ConnectorError::Conflict | ConnectorError::InvalidCredentials
        ) {
            state.stopped_error = Some(mapped.clone());
            return Err(mapped);
        }
        let retry = match error {
            ConnectorError::RateLimited { retry_after_ms } => *retry_after_ms,
            _ => state.backoff_ms,
        };
        state.backoff_ms = state.backoff_ms.saturating_mul(2).min(MAX_BACKOFF_MS);
        Ok(PollResult {
            actions: Vec::new(),
            retry_in_ms: saturating_i64(retry.min(MAX_BACKOFF_MS)),
        })
    }

    async fn process_events(
        &self,
        connector: Arc<dyn ChatConnector>,
        events: Vec<Inbound>,
    ) -> Result<Vec<ConnectorActionView>, ConnectorRuntimeError> {
        let mut result = Vec::new();
        for event in events {
            result.extend(self.process_event(&connector, event).await?);
        }
        Ok(result)
    }

    async fn process_event(
        &self,
        connector: &Arc<dyn ChatConnector>,
        event: Inbound,
    ) -> Result<Vec<ConnectorActionView>, ConnectorRuntimeError> {
        let action_id = event_action_id(&event);
        let actions = self.route_event(event);
        self.ack_optional(connector, action_id.as_deref()).await;
        self.process_route_actions(connector, actions).await
    }

    async fn process_route_actions(
        &self,
        connector: &Arc<dyn ChatConnector>,
        actions: Vec<RouteAction>,
    ) -> Result<Vec<ConnectorActionView>, ConnectorRuntimeError> {
        let mut result = Vec::new();
        for action in actions {
            result.extend(self.process_route_action(connector, action).await?);
        }
        Ok(result)
    }

    fn route_event(&self, event: Inbound) -> Vec<RouteAction> {
        let mut state = self.state.lock_or_recover();
        let store = self.store.lock_or_recover();
        let links = StoreLinks {
            store: &store,
            kind: self.kind,
        };
        let RuntimeState {
            router, pairing, ..
        } = &mut *state;
        router.route(event, &links, pairing, now_ms_u64())
    }

    async fn process_route_action(
        &self,
        connector: &Arc<dyn ChatConnector>,
        action: RouteAction,
    ) -> Result<Vec<ConnectorActionView>, ConnectorRuntimeError> {
        match action {
            RouteAction::Reply(message) => {
                drop(connector.send(self.redact_message(message)).await);
                Ok(Vec::new())
            }
            RouteAction::Paired { chat } => {
                let mut state = self.state.lock_or_recover();
                self.store
                    .lock_or_recover()
                    .link_chat(self.kind.id(), &chat.0, &chat.0, now_ms())
                    .map_err(|_| ConnectorRuntimeError::Unavailable)?;
                state.pairing_open_until_ms = None;
                Ok(vec![ConnectorActionView::Paired { chat_id: chat.0 }])
            }
            RouteAction::Approve { token } => {
                self.edit_approval_answer(connector, &token, "Approved")
                    .await;
                Ok(vec![ConnectorActionView::Approve { token }])
            }
            RouteAction::Deny { token } => {
                self.edit_approval_answer(connector, &token, "Denied").await;
                Ok(vec![ConnectorActionView::Deny { token }])
            }
            action => Ok(action_view(action).into_iter().collect()),
        }
    }

    async fn ack_optional(&self, connector: &Arc<dyn ChatConnector>, action_id: Option<&str>) {
        let Some(action_id) = action_id else {
            return;
        };
        drop(connector.ack(action_id).await);
    }

    pub(super) fn send_messages(&self, messages: Vec<Outbound>) {
        if let Ok(connector) = self.current_connector() {
            let messages = messages
                .into_iter()
                .map(|message| self.redact_message(message))
                .collect();
            drop(
                self.runtime
                    .block_on(self.send_messages_async(connector, messages)),
            );
        }
    }

    pub(super) fn send_messages_to_links(
        &self,
        links: Vec<tether_store::ConnectorLink>,
        text: &str,
    ) {
        let messages = links
            .into_iter()
            .map(|link| Outbound {
                chat: ChatId(link.chat_id),
                text: self.redact_and_cut(text),
                buttons: Vec::new(),
            })
            .collect();
        self.send_messages(messages);
    }

    async fn send_messages_async(
        &self,
        connector: Arc<dyn ChatConnector>,
        messages: Vec<Outbound>,
    ) -> Result<(), ConnectorRuntimeError> {
        for message in messages {
            connector
                .send(message)
                .await
                .map_err(|error| map_connector_error(&error))?;
        }
        Ok(())
    }

    fn redact_message(&self, mut message: Outbound) -> Outbound {
        message.text = self.redact_and_cut(&message.text);
        message
    }

    pub(super) fn redact_and_cut(&self, text: &str) -> String {
        cut_chars(
            &self.redactor.lock_or_recover().redact(text),
            OUTBOUND_LIMIT,
        )
    }
}
