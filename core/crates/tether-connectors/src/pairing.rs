//! In-memory connector pairing state.

use std::collections::HashMap;

use crate::ChatId;
use crate::random::random_string;

const CODE_LENGTH: usize = 6;
const CODE_LIFETIME_MS: u64 = 10 * 60 * 1000;
const LOCK_LIFETIME_MS: u64 = 10 * 60 * 1000;
const MAX_WRONG_TRIES: u8 = 5;
const DIGITS: &[u8] = b"0123456789";

/// The result of a pairing attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PairOutcome {
    /// The chat is now paired.
    Paired,
    /// The code did not match.
    WrongCode,
    /// The code passed its lifetime.
    Expired,
    /// Pairing is locked until the given time.
    Locked {
        /// Millisecond timestamp when pairing may resume.
        until_ms: u64,
    },
    /// No pairing code is active.
    NoCode,
}

#[derive(Debug, Default)]
struct PairingCode {
    value: Option<String>,
    created_at_ms: u64,
    wrong_tries: HashMap<ChatId, u8>,
    locked_until_ms: HashMap<ChatId, u64>,
}

/// Holds one short-lived pairing code.
#[derive(Debug, Default)]
pub struct Pairing {
    code: PairingCode,
}

impl Pairing {
    /// Replaces the active code with a new secure six-digit code. Returns `None`, and keeps the
    /// old code, when the system has no secure random source.
    pub fn new_code(&mut self, now_ms: u64) -> Option<String> {
        let code = random_string(CODE_LENGTH, DIGITS)?;
        self.code = PairingCode {
            value: Some(code.clone()),
            created_at_ms: now_ms,
            wrong_tries: HashMap::new(),
            locked_until_ms: HashMap::new(),
        };
        Some(code)
    }

    /// Attempts to pair a chat at the supplied clock time.
    pub fn try_pair(&mut self, candidate: &str, chat: &ChatId, now_ms: u64) -> PairOutcome {
        let Some(active) = self.code.value.as_ref() else {
            return PairOutcome::NoCode;
        };
        if now_ms.saturating_sub(self.code.created_at_ms) >= CODE_LIFETIME_MS {
            self.code = PairingCode::default();
            return PairOutcome::Expired;
        }
        if let Some(until_ms) = self.active_lock(chat, now_ms) {
            return PairOutcome::Locked { until_ms };
        }
        if self.code.locked_until_ms.remove(chat).is_some() {
            self.code.wrong_tries.remove(chat);
        }
        if constant_time_equal(active.as_bytes(), candidate.as_bytes()) {
            self.code = PairingCode::default();
            return PairOutcome::Paired;
        }
        let tries = self.code.wrong_tries.entry(chat.clone()).or_default();
        *tries = tries.saturating_add(1);
        if *tries >= MAX_WRONG_TRIES {
            let code_expires_at = self.code.created_at_ms.saturating_add(CODE_LIFETIME_MS);
            let until_ms = now_ms.saturating_add(LOCK_LIFETIME_MS).min(code_expires_at);
            self.code.locked_until_ms.insert(chat.clone(), until_ms);
            return PairOutcome::Locked { until_ms };
        }
        PairOutcome::WrongCode
    }

    fn active_lock(&self, chat: &ChatId, now_ms: u64) -> Option<u64> {
        self.code
            .locked_until_ms
            .get(chat)
            .copied()
            .filter(|until_ms| now_ms < *until_ms)
    }
}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    let mut difference = left.len() ^ right.len();
    for index in 0..left.len().max(right.len()) {
        difference |= usize::from(left.get(index).copied().unwrap_or(0))
            ^ usize::from(right.get(index).copied().unwrap_or(0));
    }
    difference == 0
}
