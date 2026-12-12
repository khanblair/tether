//! Public scheduler models shared with the platform boundary.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A task or run operation failed.
#[derive(Debug, Error)]
pub enum ScheduleError {
    /// The task or run ID was not found.
    #[error("scheduled task or run not found")]
    NotFound,
    /// The task definition is invalid.
    #[error("invalid scheduled task: {0}")]
    Invalid(&'static str),
    /// The task already has an active run.
    #[error("scheduled task is already running")]
    AlreadyRunning,
    /// The task is disabled.
    #[error("scheduled task is disabled")]
    Disabled,
    /// The run has already ended.
    #[error("scheduled run has ended")]
    RunEnded,
    /// Local storage failed.
    #[error("scheduled task storage error: {0}")]
    Io(#[from] std::io::Error),
    /// Saved data is malformed.
    #[error("scheduled task data error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Daily or weekly recurrence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    /// Every local calendar day.
    Daily,
    /// One local weekday each week.
    Weekly,
}

/// A local-clock recurrence. Weekdays use ISO numbering, Monday = 1.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recurrence {
    /// Daily or weekly.
    pub frequency: Frequency,
    /// Local hour, 0–23.
    pub hour: u8,
    /// Local minute, 0–59.
    pub minute: u8,
    /// Required for a weekly task, 1–7.
    pub day_of_week: Option<u8>,
}

/// The permission mode saved with a task. Bypass runs commands, network calls,
/// and normal pushes with no approval; force pushes and logins are refused by
/// the app during a scheduled run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// Ask before file or network mutations.
    Ask,
    /// Accept edit approvals, while other approvals still stop.
    AcceptEdits,
    /// Plan before changing the workspace.
    Plan,
    /// Run commands, network calls, and normal pushes without approval.
    Bypass,
}

/// User-editable task definition. The project, provider, and model may be blank in a disabled draft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleDraft {
    /// Catalog ID when this task started as a bundled template.
    #[serde(default)]
    pub template_id: Option<String>,
    /// Drawer and notification title.
    pub title: String,
    /// Prompt passed to the agent when a run starts.
    pub prompt: String,
    /// Source project ID. Blank means the task runs as a chat.
    pub project_id: String,
    /// Provider name.
    pub provider: String,
    /// Provider model ID.
    pub model_id: String,
    /// Clock recurrence.
    pub recurrence: Recurrence,
    /// IANA time-zone ID.
    pub time_zone_id: String,
    /// Whether an active network connection is required.
    pub requires_network: bool,
    /// Permission mode.
    pub permission_mode: PermissionMode,
    /// Per-run spend cap in minor currency units.
    pub max_spend_minor: Option<u64>,
}

impl ScheduleDraft {
    /// Checks safe bounds and required fields for a saved draft.
    ///
    /// # Errors
    /// Returns an error for an empty title or prompt, invalid recurrence, time zone, or spend cap.
    pub fn validate(&self) -> Result<(), ScheduleError> {
        if self.template_id.as_ref().is_some_and(|id| {
            id.len() > 80
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        }) {
            return Err(ScheduleError::Invalid("template ID"));
        }
        if self.title.trim().is_empty() || self.title.chars().count() > 160 {
            return Err(ScheduleError::Invalid("title"));
        }
        if self.prompt.trim().is_empty() || self.prompt.len() > 16_384 {
            return Err(ScheduleError::Invalid("prompt"));
        }
        if self.recurrence.hour > 23 || self.recurrence.minute > 59 {
            return Err(ScheduleError::Invalid("time"));
        }
        if self.recurrence.frequency == Frequency::Weekly
            && !matches!(self.recurrence.day_of_week, Some(1..=7))
        {
            return Err(ScheduleError::Invalid("weekday"));
        }
        if self.recurrence.frequency == Frequency::Daily && self.recurrence.day_of_week.is_some() {
            return Err(ScheduleError::Invalid("weekday"));
        }
        if self.time_zone_id.is_empty()
            || self.time_zone_id.len() > 128
            || !self.time_zone_id.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'_' | b'-' | b'+')
            })
        {
            return Err(ScheduleError::Invalid("time zone"));
        }
        if self.max_spend_minor == Some(0) {
            return Err(ScheduleError::Invalid("spend limit"));
        }
        Ok(())
    }

    /// Checks fields needed before a task can run.
    ///
    /// # Errors
    /// Returns an error for an invalid draft or a missing provider or model.
    pub fn validate_for_run(&self) -> Result<(), ScheduleError> {
        self.validate()?;
        if self.provider.trim().is_empty() || self.model_id.trim().is_empty() {
            return Err(ScheduleError::Invalid("provider or model"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_serializes_and_validates() {
        let serialized = serde_json::to_string(&PermissionMode::Bypass).unwrap();
        assert_eq!(serialized, "\"bypass\"");
        assert_eq!(
            serde_json::from_str::<PermissionMode>(&serialized).unwrap(),
            PermissionMode::Bypass
        );

        let draft = ScheduleDraft {
            template_id: None,
            title: "Briefing".into(),
            prompt: "Summarize the project".into(),
            project_id: String::new(),
            provider: String::new(),
            model_id: String::new(),
            recurrence: Recurrence {
                frequency: Frequency::Daily,
                hour: 9,
                minute: 0,
                day_of_week: None,
            },
            time_zone_id: "UTC".into(),
            requires_network: true,
            permission_mode: PermissionMode::Bypass,
            max_spend_minor: None,
        };
        assert!(draft.validate().is_ok());
    }

    #[test]
    fn validate_for_run_allows_a_blank_project() {
        let draft = ScheduleDraft {
            project_id: String::new(),
            provider: "provider".into(),
            model_id: "model".into(),
            ..valid_draft()
        };

        assert!(draft.validate_for_run().is_ok());
    }

    #[test]
    fn validate_for_run_rejects_a_blank_provider() {
        let draft = ScheduleDraft {
            provider: String::new(),
            ..valid_draft()
        };

        assert!(matches!(
            draft.validate_for_run(),
            Err(ScheduleError::Invalid("provider or model"))
        ));
    }

    #[test]
    fn validate_for_run_rejects_a_blank_model_id() {
        let draft = ScheduleDraft {
            model_id: String::new(),
            ..valid_draft()
        };

        assert!(matches!(
            draft.validate_for_run(),
            Err(ScheduleError::Invalid("provider or model"))
        ));
    }

    fn valid_draft() -> ScheduleDraft {
        ScheduleDraft {
            template_id: None,
            title: "Briefing".into(),
            prompt: "Summarize the project".into(),
            project_id: "project".into(),
            provider: "provider".into(),
            model_id: "model".into(),
            recurrence: Recurrence {
                frequency: Frequency::Daily,
                hour: 9,
                minute: 0,
                day_of_week: None,
            },
            time_zone_id: "UTC".into(),
            requires_network: true,
            permission_mode: PermissionMode::Ask,
            max_spend_minor: None,
        }
    }
}

/// Durable task state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleTask {
    /// Stable ID.
    pub id: String,
    /// Editable definition.
    pub draft: ScheduleDraft,
    /// Disabled tasks never acquire timed runs.
    pub enabled: bool,
    /// Next due epoch millisecond, when enabled.
    pub next_run_at_ms: Option<i64>,
    /// Most recent run start epoch millisecond.
    pub last_run_at_ms: Option<i64>,
    /// Most recent run status.
    pub last_status: Option<RunStatus>,
    /// Currently active run ID.
    pub running_run_id: Option<String>,
}

/// Durable run outcome, including pending approval and delays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Waiting to start.
    Queued,
    /// Agent turn is active.
    Running,
    /// A user approval pauses the turn.
    WaitingApproval,
    /// A prerequisite prevents the run.
    Blocked,
    /// OS delivery happened late.
    Delayed,
    /// The agent or executor failed.
    Failed,
    /// Turn completed.
    Completed,
    /// Owner stopped the run.
    Stopped,
    /// The occurrence was skipped by the missed-run policy.
    Missed,
}

impl RunStatus {
    pub(crate) const fn active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Running | Self::WaitingApproval | Self::Delayed
        )
    }
}

/// One run attempt, with a safe reason and its resulting session link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// Stable ID.
    pub id: String,
    /// Parent task ID.
    pub task_id: String,
    /// Current outcome.
    pub status: RunStatus,
    /// Planned time in epoch milliseconds.
    pub scheduled_at_ms: i64,
    /// Actual start time.
    pub started_at_ms: Option<i64>,
    /// End time.
    pub finished_at_ms: Option<i64>,
    /// Safe status explanation.
    pub reason: Option<String>,
    /// Related session ID.
    pub session_id: Option<String>,
}

/// Local starter catalog entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleTemplate {
    /// Stable ID.
    pub id: &'static str,
    /// Definition version. Existing local task copies are never rewritten.
    pub version: u32,
    /// Title suggested for the copied task.
    pub title: &'static str,
    /// Gallery explanation.
    pub description: &'static str,
    /// Capability the project/model must have.
    pub required_capability: &'static str,
    /// Prompt copied into the disabled draft.
    pub prompt: &'static str,
}
