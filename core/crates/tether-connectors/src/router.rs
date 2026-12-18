//! Pure routing for connector messages and callbacks.

use std::collections::{HashMap, VecDeque};

use crate::random::random_string;
use crate::{Button, ChatId, Inbound, Outbound, PairOutcome, Pairing};

/// Help text returned for unknown or malformed commands.
pub const HELP_TEXT: &str = "/help\n/projects\n/status\n/run <project> <task>\n/stop";

/// Number of random characters in an approval callback token.
pub const APPROVAL_TOKEN_LENGTH: usize = 12;

const APPROVAL_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
/// How often to draw a token that no live approval already uses. A clash is very unlikely, so a
/// few tries are enough.
const TOKEN_ATTEMPTS: usize = 4;
const RATE_WINDOW_MS: u64 = 60 * 1000;
const RATE_LIMIT: usize = 20;
const MAX_RATE_CHATS: usize = 1024;

/// A link lookup used by the pure router.
pub trait LinkedChats {
    /// Returns whether the chat has completed pairing.
    fn is_linked(&self, chat: &ChatId) -> bool;
}

/// Details of one pending approval.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingApprovalInfo {
    /// Chat that can answer the approval.
    pub chat: ChatId,
    /// Session title shown to the user.
    pub title: String,
    /// Tool name shown to the user.
    pub tool: String,
    /// Exact target shown to the user.
    pub target: String,
    /// Session identifier kept out of outbound callback data.
    pub session_id: String,
    /// Call identifier kept out of outbound callback data.
    pub call_id: String,
    /// Time at which the approval expires.
    pub expires_at_ms: u64,
}

/// Work selected by the connector router.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RouteAction {
    /// Send a reply to the source chat.
    Reply(Outbound),
    /// Start a session for a project and task.
    StartTask {
        /// Source chat.
        chat: ChatId,
        /// Project number or name.
        project: String,
        /// Task text.
        task: String,
    },
    /// Approve a pending tool call.
    Approve {
        /// Opaque approval token.
        token: String,
    },
    /// Deny a pending tool call.
    Deny {
        /// Opaque approval token.
        token: String,
    },
    /// Stop the last session started by a chat.
    Stop {
        /// Source chat.
        chat: ChatId,
    },
    /// Ask the runtime for projects.
    ListProjects {
        /// Source chat.
        chat: ChatId,
    },
    /// Ask the runtime for status.
    Status {
        /// Source chat.
        chat: ChatId,
    },
    /// Record a newly paired chat.
    Paired {
        /// Newly paired chat.
        chat: ChatId,
    },
    /// Drop the event without a reply.
    Ignore,
}

/// Pure connector event router.
#[derive(Debug, Default)]
pub struct Router {
    rate_events: HashMap<ChatId, VecDeque<u64>>,
    approvals: HashMap<String, PendingApprovalInfo>,
}

impl Router {
    /// Creates an empty router.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes one inbound event at the supplied clock time.
    pub fn route(
        &mut self,
        event: Inbound,
        linked: &dyn LinkedChats,
        pairing: &mut Pairing,
        now_ms: u64,
    ) -> Vec<RouteAction> {
        let (chat, private) = event_chat(&event);
        let pair = match &event {
            Inbound::Message {
                text,
                private: true,
                ..
            } => pair_code(text),
            _ => None,
        };
        if let Some(code) = pair {
            return self.route_pair(chat, code, pairing, now_ms);
        }
        if !linked.is_linked(&chat) || !private {
            return vec![RouteAction::Ignore];
        }
        if !self.accept_event(&chat, now_ms) {
            return vec![RouteAction::Ignore];
        }
        match event {
            Inbound::Message { text, .. } => route_text(chat, &text),
            Inbound::Action { data, .. } => self.route_callback(&chat, &data, now_ms),
        }
    }

    /// Registers an approval and returns its token and outbound message. Returns `None`, and
    /// registers nothing, when the system has no secure random source.
    pub fn register_approval(
        &mut self,
        request: PendingApprovalInfo,
    ) -> Option<(String, Outbound)> {
        let token = self.new_token()?;
        let message = Outbound {
            chat: request.chat.clone(),
            text: format!(
                "{}\nTool: {}\nTarget: {}",
                request.title, request.tool, request.target
            ),
            buttons: vec![
                Button {
                    label: "Approve".into(),
                    data: format!("ok:{token}"),
                },
                Button {
                    label: "Deny".into(),
                    data: format!("no:{token}"),
                },
            ],
        };
        self.approvals.insert(token.clone(), request);
        Some((token, message))
    }

    /// Removes an approval before its normal expiry.
    pub fn expire_approval(&mut self, token: &str) {
        self.approvals.remove(token);
    }

    fn new_token(&self) -> Option<String> {
        (0..TOKEN_ATTEMPTS).find_map(|_| {
            random_string(APPROVAL_TOKEN_LENGTH, APPROVAL_ALPHABET)
                .filter(|token| !self.approvals.contains_key(token))
        })
    }

    fn route_pair(
        &mut self,
        chat: ChatId,
        code: &str,
        pairing: &mut Pairing,
        now_ms: u64,
    ) -> Vec<RouteAction> {
        if !self.accept_event(&chat, now_ms) {
            return vec![RouteAction::Ignore];
        }
        match pairing.try_pair(code, &chat, now_ms) {
            PairOutcome::Paired => vec![RouteAction::Paired { chat }],
            PairOutcome::WrongCode
            | PairOutcome::Expired
            | PairOutcome::Locked { .. }
            | PairOutcome::NoCode => vec![RouteAction::Ignore],
        }
    }

    fn route_callback(&mut self, chat: &ChatId, data: &str, now_ms: u64) -> Vec<RouteAction> {
        let Some((kind, token)) = data.split_once(':') else {
            return vec![RouteAction::Ignore];
        };
        if token.is_empty() || !matches!(kind, "ok" | "no") {
            return vec![RouteAction::Ignore];
        }
        let Some(request) = self.approvals.get(token) else {
            return vec![RouteAction::Ignore];
        };
        if request.chat != *chat {
            return vec![RouteAction::Ignore];
        }
        if now_ms >= request.expires_at_ms {
            self.approvals.remove(token);
            return vec![RouteAction::Ignore];
        }
        self.approvals.remove(token);
        if kind == "ok" {
            vec![RouteAction::Approve {
                token: token.to_owned(),
            }]
        } else {
            vec![RouteAction::Deny {
                token: token.to_owned(),
            }]
        }
    }

    fn accept_event(&mut self, chat: &ChatId, now_ms: u64) -> bool {
        self.prune_rate_events(now_ms, chat);
        let events = self.rate_events.entry(chat.clone()).or_default();
        if events.len() >= RATE_LIMIT {
            return false;
        }
        events.push_back(now_ms);
        true
    }

    fn prune_rate_events(&mut self, now_ms: u64, chat: &ChatId) {
        self.rate_events
            .retain(|_, events| retain_recent_events(events, now_ms));
        if self.rate_events.contains_key(chat) || self.rate_events.len() < MAX_RATE_CHATS {
            return;
        }
        let Some(oldest) = self.rate_events.keys().next().cloned() else {
            return;
        };
        self.rate_events.remove(&oldest);
    }
}

fn retain_recent_events(events: &mut VecDeque<u64>, now_ms: u64) -> bool {
    while events
        .front()
        .is_some_and(|seen| now_ms.saturating_sub(*seen) >= RATE_WINDOW_MS)
    {
        events.pop_front();
    }
    !events.is_empty()
}

fn event_chat(event: &Inbound) -> (ChatId, bool) {
    match event {
        Inbound::Message { chat, private, .. } => (chat.clone(), *private),
        Inbound::Action { chat, .. } => (chat.clone(), true),
    }
}

fn pair_code(text: &str) -> Option<&str> {
    let mut words = text.split_whitespace();
    let command = words.next()?;
    let code = words.next()?;
    (command.eq_ignore_ascii_case("/pair") && words.next().is_none()).then_some(code)
}

fn route_text(chat: ChatId, text: &str) -> Vec<RouteAction> {
    let trimmed = text.trim();
    let mut words = trimmed.split_whitespace();
    let Some(command) = words.next() else {
        return help_reply(chat);
    };
    match command.to_ascii_lowercase().as_str() {
        "/help" if words.next().is_none() => help_reply(chat),
        "/projects" if words.next().is_none() => vec![RouteAction::ListProjects { chat }],
        "/status" if words.next().is_none() => vec![RouteAction::Status { chat }],
        "/stop" if words.next().is_none() => vec![RouteAction::Stop { chat }],
        "/run" => route_run(chat, trimmed, command.len()),
        _ => help_reply(chat),
    }
}

fn route_run(chat: ChatId, text: &str, command_length: usize) -> Vec<RouteAction> {
    let remainder = text.get(command_length..).map_or("", str::trim);
    let mut fields = remainder.splitn(2, char::is_whitespace);
    let Some(project) = fields.next().filter(|value| !value.is_empty()) else {
        return help_reply(chat);
    };
    let Some(task) = fields
        .next()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return help_reply(chat);
    };
    vec![RouteAction::StartTask {
        chat,
        project: project.to_owned(),
        task: task.to_owned(),
    }]
}

fn help_reply(chat: ChatId) -> Vec<RouteAction> {
    vec![RouteAction::Reply(Outbound {
        chat,
        text: HELP_TEXT.into(),
        buttons: Vec::new(),
    })]
}

#[cfg(test)]
mod tests {
    use super::{ChatId, MAX_RATE_CHATS, RATE_WINDOW_MS, Router};

    #[test]
    fn quiet_chat_rate_events_are_pruned() {
        let mut router = Router::new();
        for index in 0..3 {
            assert!(router.accept_event(&ChatId(format!("chat-{index}")), 0));
        }
        assert_eq!(router.rate_events.len(), 3);

        assert!(router.accept_event(&ChatId("new-chat".into()), RATE_WINDOW_MS));

        assert_eq!(router.rate_events.len(), 1);
    }

    #[test]
    fn rate_event_chat_map_is_capped() {
        let mut router = Router::new();
        for index in 0..=MAX_RATE_CHATS {
            assert!(router.accept_event(&ChatId(format!("chat-{index}")), 0));
        }

        assert!(router.rate_events.len() <= MAX_RATE_CHATS);
    }
}
