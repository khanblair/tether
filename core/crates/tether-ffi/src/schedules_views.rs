//! Platform records and conversions for scheduled tasks and runs.

use tether_schedules::{
    Frequency, PermissionMode, Recurrence, Run, RunStatus, ScheduleDraft, ScheduleTask,
};

use crate::schedules::ScheduleRuntimeError;

/// Editable task fields at the platform boundary.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ScheduleDraftView {
    /// Catalog ID for an editable template copy.
    pub template_id: Option<String>,
    /// Drawer title.
    pub title: String,
    /// Prompt sent to the agent.
    pub prompt: String,
    /// Source project ID.
    pub project_id: String,
    /// Provider enum name.
    pub provider: String,
    /// Provider model ID.
    pub model_id: String,
    /// Daily or weekly.
    pub frequency: String,
    /// Local hour.
    pub hour: u8,
    /// Local minute.
    pub minute: u8,
    /// ISO weekday for weekly recurrence.
    pub day_of_week: Option<u8>,
    /// IANA time-zone ID.
    pub time_zone_id: String,
    /// Require an active connection.
    pub requires_network: bool,
    /// Ask, accept_edits, plan, or bypass.
    pub permission_mode: String,
    /// Per-run spend cap in minor units.
    pub max_spend_minor: Option<u64>,
}

/// Durable task state.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ScheduleTaskView {
    /// Stable ID.
    pub id: String,
    /// Saved definition.
    pub draft: ScheduleDraftView,
    /// Whether future timed runs are enabled.
    pub enabled: bool,
    /// Next due time in epoch milliseconds.
    pub next_run_at_ms: Option<i64>,
    /// Last run start time.
    pub last_run_at_ms: Option<i64>,
    /// Last run status.
    pub last_status: Option<String>,
    /// Active run ID.
    pub running_run_id: Option<String>,
}

/// One durable attempt and its session link.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ScheduleRunView {
    /// Stable ID.
    pub id: String,
    /// Source task ID.
    pub task_id: String,
    /// Status name.
    pub status: String,
    /// Planned time in epoch milliseconds.
    pub scheduled_at_ms: i64,
    /// Actual start time.
    pub started_at_ms: Option<i64>,
    /// End time.
    pub finished_at_ms: Option<i64>,
    /// Safe explanation.
    pub reason: Option<String>,
    /// Related session ID.
    pub session_id: Option<String>,
}

/// One starter in the local template gallery.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ScheduleTemplateView {
    /// Stable catalog ID.
    pub id: String,
    /// Version of this bundled definition.
    pub version: u32,
    /// Suggested title.
    pub title: String,
    /// Gallery description.
    pub description: String,
    /// Required project or model capability.
    pub required_capability: String,
}

impl TryFrom<ScheduleDraftView> for ScheduleDraft {
    type Error = ScheduleRuntimeError;

    fn try_from(value: ScheduleDraftView) -> Result<Self, Self::Error> {
        let frequency = match value.frequency.to_ascii_lowercase().as_str() {
            "daily" => Frequency::Daily,
            "weekly" => Frequency::Weekly,
            _ => return Err(ScheduleRuntimeError::Invalid),
        };
        let permission_mode = match value.permission_mode.to_ascii_lowercase().as_str() {
            "ask" => PermissionMode::Ask,
            "acceptedits" | "accept_edits" => PermissionMode::AcceptEdits,
            "plan" => PermissionMode::Plan,
            "bypass" => PermissionMode::Bypass,
            _ => return Err(ScheduleRuntimeError::Invalid),
        };
        Ok(Self {
            template_id: value.template_id,
            title: value.title,
            prompt: value.prompt,
            project_id: value.project_id,
            provider: value.provider,
            model_id: value.model_id,
            recurrence: Recurrence {
                frequency,
                hour: value.hour,
                minute: value.minute,
                day_of_week: value.day_of_week,
            },
            time_zone_id: value.time_zone_id,
            requires_network: value.requires_network,
            permission_mode,
            max_spend_minor: value.max_spend_minor,
        })
    }
}

impl From<ScheduleDraft> for ScheduleDraftView {
    fn from(value: ScheduleDraft) -> Self {
        Self {
            template_id: value.template_id,
            title: value.title,
            prompt: value.prompt,
            project_id: value.project_id,
            provider: value.provider,
            model_id: value.model_id,
            frequency: match value.recurrence.frequency {
                Frequency::Daily => "daily",
                Frequency::Weekly => "weekly",
            }
            .into(),
            hour: value.recurrence.hour,
            minute: value.recurrence.minute,
            day_of_week: value.recurrence.day_of_week,
            time_zone_id: value.time_zone_id,
            requires_network: value.requires_network,
            permission_mode: match value.permission_mode {
                PermissionMode::Ask => "ask",
                PermissionMode::AcceptEdits => "accept_edits",
                PermissionMode::Plan => "plan",
                PermissionMode::Bypass => "bypass",
            }
            .into(),
            max_spend_minor: value.max_spend_minor,
        }
    }
}

impl From<ScheduleTask> for ScheduleTaskView {
    fn from(value: ScheduleTask) -> Self {
        Self {
            id: value.id,
            draft: value.draft.into(),
            enabled: value.enabled,
            next_run_at_ms: value.next_run_at_ms,
            last_run_at_ms: value.last_run_at_ms,
            last_status: value
                .last_status
                .map(|status| status_name(status).to_owned()),
            running_run_id: value.running_run_id,
        }
    }
}

impl From<Run> for ScheduleRunView {
    fn from(value: Run) -> Self {
        Self {
            id: value.id,
            task_id: value.task_id,
            status: status_name(value.status).to_owned(),
            scheduled_at_ms: value.scheduled_at_ms,
            started_at_ms: value.started_at_ms,
            finished_at_ms: value.finished_at_ms,
            reason: value.reason,
            session_id: value.session_id,
        }
    }
}

const fn status_name(status: RunStatus) -> &'static str {
    match status {
        RunStatus::Queued => "queued",
        RunStatus::Running => "running",
        RunStatus::WaitingApproval => "waiting_approval",
        RunStatus::Blocked => "blocked",
        RunStatus::Delayed => "delayed",
        RunStatus::Failed => "failed",
        RunStatus::Completed => "completed",
        RunStatus::Stopped => "stopped",
        RunStatus::Missed => "missed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft_view(permission_mode: &str) -> ScheduleDraftView {
        ScheduleDraftView {
            template_id: None,
            title: "Briefing".into(),
            prompt: "Summarize the project".into(),
            project_id: String::new(),
            provider: String::new(),
            model_id: String::new(),
            frequency: "DAILY".into(),
            hour: 9,
            minute: 0,
            day_of_week: None,
            time_zone_id: "UTC".into(),
            requires_network: true,
            permission_mode: permission_mode.into(),
            max_spend_minor: None,
        }
    }

    #[test]
    fn bypass_permission_mode_round_trips() {
        let draft: ScheduleDraft = draft_view("ByPaSs").try_into().unwrap();

        assert_eq!(draft.permission_mode, PermissionMode::Bypass);
        assert_eq!(ScheduleDraftView::from(draft).permission_mode, "bypass");
    }
}
