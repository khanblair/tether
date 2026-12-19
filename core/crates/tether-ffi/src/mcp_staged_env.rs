//! Secret environment values staged for one MCP add approval.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tether_secrets::Secret;

const MAX_ENTRIES: usize = 16;
const MAX_STAGED_CALLS: usize = 8;
const MAX_VALUE_BYTES: usize = 8 * 1024;
const EXPIRY: Duration = Duration::from_secs(10 * 60);

pub(crate) struct StagedMcpEnv {
    entries: Mutex<VecDeque<StagedCall>>,
    clock: Arc<dyn Fn() -> Instant + Send + Sync>,
}

struct StagedCall {
    tool_call_id: String,
    staged_at: Instant,
    entries: Vec<(String, Secret)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StageError {
    EmptyId,
    EmptyEntries,
    TooManyEntries,
    InvalidName,
    DuplicateName,
    ValueTooLong,
}

impl StagedMcpEnv {
    pub(crate) fn new() -> Self {
        Self::with_clock(Arc::new(Instant::now))
    }

    pub(crate) fn with_clock(clock: Arc<dyn Fn() -> Instant + Send + Sync>) -> Self {
        Self {
            entries: Mutex::new(VecDeque::new()),
            clock,
        }
    }

    pub(crate) fn stage(
        &self,
        tool_call_id: &str,
        entries: Vec<(String, Secret)>,
    ) -> Result<(), StageError> {
        validate_entries(tool_call_id, &entries)?;
        let now = (self.clock)();
        let mut staged = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        remove_expired(&mut staged, now);
        staged.retain(|entry| entry.tool_call_id != tool_call_id);
        while staged.len() >= MAX_STAGED_CALLS {
            drop(staged.pop_front());
        }
        staged.push_back(StagedCall {
            tool_call_id: tool_call_id.to_owned(),
            staged_at: now,
            entries,
        });
        Ok(())
    }

    pub(crate) fn take(&self, tool_call_id: &str) -> Option<Vec<(String, Secret)>> {
        let now = (self.clock)();
        let mut staged = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        remove_expired(&mut staged, now);
        let index = staged
            .iter()
            .position(|entry| entry.tool_call_id == tool_call_id)?;
        staged.remove(index).map(|entry| entry.entries)
    }

    pub(crate) fn clear(&self, tool_call_id: &str) {
        let now = (self.clock)();
        let mut staged = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        remove_expired(&mut staged, now);
        staged.retain(|entry| entry.tool_call_id != tool_call_id);
    }
}

impl Default for StagedMcpEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for StagedMcpEnv {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.entries.lock().map_or(0, |entries| entries.len());
        formatter
            .debug_struct("StagedMcpEnv")
            .field("staged_calls", &count)
            .finish_non_exhaustive()
    }
}

pub(crate) fn valid_env_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.bytes().enumerate().all(|(index, byte)| {
            if index == 0 {
                byte.is_ascii_alphabetic() || byte == b'_'
            } else {
                byte.is_ascii_alphanumeric() || byte == b'_'
            }
        })
}

fn validate_entries(tool_call_id: &str, entries: &[(String, Secret)]) -> Result<(), StageError> {
    if tool_call_id.is_empty() {
        return Err(StageError::EmptyId);
    }
    if entries.is_empty() {
        return Err(StageError::EmptyEntries);
    }
    if entries.len() > MAX_ENTRIES {
        return Err(StageError::TooManyEntries);
    }
    for (index, (name, value)) in entries.iter().enumerate() {
        if !valid_env_name(name) {
            return Err(StageError::InvalidName);
        }
        if entries[..index].iter().any(|(seen, _)| seen == name) {
            return Err(StageError::DuplicateName);
        }
        if value.expose().len() > MAX_VALUE_BYTES {
            return Err(StageError::ValueTooLong);
        }
    }
    Ok(())
}

fn remove_expired(entries: &mut VecDeque<StagedCall>, now: Instant) {
    entries.retain(|entry| now.saturating_duration_since(entry.staged_at) < EXPIRY);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn clock() -> (Arc<AtomicU64>, Arc<dyn Fn() -> Instant + Send + Sync>) {
        let ticks = Arc::new(AtomicU64::new(0));
        let clock_ticks = Arc::clone(&ticks);
        let clock = Arc::new(move || {
            Instant::now() + Duration::from_secs(clock_ticks.load(Ordering::Relaxed))
        }) as Arc<dyn Fn() -> Instant + Send + Sync>;
        (ticks, clock)
    }

    fn value(name: &str, text: &str) -> (String, Secret) {
        (name.to_owned(), Secret::from_text(text))
    }

    #[test]
    fn takes_once_and_expires() {
        let (ticks, clock) = clock();
        let staged = StagedMcpEnv::with_clock(clock);
        staged
            .stage("call", vec![value("TOKEN", "secret")])
            .unwrap();
        assert!(staged.take("call").is_some());
        assert!(staged.take("call").is_none());
        staged.stage("old", vec![value("TOKEN", "secret")]).unwrap();
        ticks.store(601, Ordering::Relaxed);
        assert!(staged.take("old").is_none());
    }

    #[test]
    fn drops_oldest_when_eight_calls_are_staged() {
        let staged = StagedMcpEnv::new();
        for index in 0..9 {
            staged
                .stage(&format!("call-{index}"), vec![value("TOKEN", "secret")])
                .unwrap();
        }
        assert!(staged.take("call-0").is_none());
        assert!(staged.take("call-1").is_some());
        assert!(staged.take("call-8").is_some());
    }

    #[test]
    fn rejects_limits_duplicates_and_bad_names() {
        let staged = StagedMcpEnv::new();
        assert_eq!(
            staged.stage("", vec![value("TOKEN", "secret")]),
            Err(StageError::EmptyId)
        );
        assert_eq!(
            staged.stage("call", Vec::new()),
            Err(StageError::EmptyEntries)
        );
        assert_eq!(
            staged.stage(
                "call",
                (0..17)
                    .map(|index| value(&format!("TOKEN_{index}"), "secret"))
                    .collect()
            ),
            Err(StageError::TooManyEntries)
        );
        assert_eq!(
            staged.stage("call", vec![value("bad-name", "secret")]),
            Err(StageError::InvalidName)
        );
        assert_eq!(
            staged.stage(
                "call",
                vec![value("TOKEN", "secret"), value("TOKEN", "again")]
            ),
            Err(StageError::DuplicateName)
        );
        assert_eq!(
            staged.stage(
                "call",
                vec![value("TOKEN", &"x".repeat(MAX_VALUE_BYTES + 1))]
            ),
            Err(StageError::ValueTooLong)
        );
    }

    #[test]
    fn debug_has_counts_but_no_values() {
        let staged = StagedMcpEnv::new();
        staged
            .stage("call", vec![value("TOKEN", "secret-value")])
            .unwrap();
        let debug = format!("{staged:?}");
        assert!(debug.contains("staged_calls"));
        assert!(!debug.contains("secret-value"));
    }
}
