//! Durable scheduled-task definitions and run transitions for Android.

use std::path::Path;
use std::sync::Arc;

use tether_schedules::{RunStatus, ScheduleError, ScheduleStore, templates};

pub use crate::schedules_views::{
    ScheduleDraftView, ScheduleRunView, ScheduleTaskView, ScheduleTemplateView,
};

/// A task operation failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ScheduleRuntimeError {
    /// The task or run ID is unknown.
    #[error("scheduled task not found")]
    NotFound,
    /// The definition or requested transition is invalid.
    #[error("invalid scheduled task")]
    Invalid,
    /// Another run is active.
    #[error("scheduled task already running")]
    AlreadyRunning,
    /// The task is disabled.
    #[error("scheduled task disabled")]
    Disabled,
    /// The run already ended.
    #[error("scheduled run ended")]
    RunEnded,
    /// Private storage is unavailable.
    #[error("scheduled task storage unavailable")]
    Unavailable,
}

/// Opens the Rust scheduler in app-private storage.
#[derive(uniffi::Object)]
pub struct ScheduleRuntime {
    store: ScheduleStore,
}

#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI exported methods receive owned values"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "UniFFI run completion carries the persisted outcome"
)]
impl ScheduleRuntime {
    /// Opens the task store.
    ///
    /// # Errors
    /// Returns an error if the saved store is unavailable.
    #[uniffi::constructor]
    pub fn new(root: &str) -> Result<Arc<Self>, ScheduleRuntimeError> {
        Ok(Arc::new(Self {
            store: ScheduleStore::open(Path::new(root)).map_err(map_error)?,
        }))
    }

    /// Lists saved tasks.
    ///
    /// # Errors
    /// Returns an error when storage cannot read.
    pub fn list(&self) -> Result<Vec<ScheduleTaskView>, ScheduleRuntimeError> {
        self.store
            .list()
            .map(|tasks| tasks.into_iter().map(Into::into).collect())
            .map_err(map_error)
    }

    /// Loads one task.
    ///
    /// # Errors
    /// Returns an error when the ID is unknown.
    pub fn get(&self, id: String) -> Result<ScheduleTaskView, ScheduleRuntimeError> {
        self.store.get(&id).map(Into::into).map_err(map_error)
    }

    /// Creates a disabled task draft.
    ///
    /// # Errors
    /// Returns an error when fields are invalid or storage fails.
    pub fn create(
        &self,
        draft: ScheduleDraftView,
    ) -> Result<ScheduleTaskView, ScheduleRuntimeError> {
        self.store
            .create(draft.try_into()?)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Saves a task definition.
    ///
    /// # Errors
    /// Returns an error when the task is active or fields are invalid.
    pub fn update(
        &self,
        id: String,
        draft: ScheduleDraftView,
        now_ms: i64,
    ) -> Result<ScheduleTaskView, ScheduleRuntimeError> {
        self.store
            .update(&id, draft.try_into()?, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Deletes a task and its history.
    ///
    /// # Errors
    /// Returns an error when it is active or unknown.
    pub fn delete(&self, id: String) -> Result<(), ScheduleRuntimeError> {
        self.store.delete(&id).map_err(map_error)
    }

    /// Controls future timed runs, leaving an active run separate.
    ///
    /// # Errors
    /// Returns an error when enabling an incomplete task.
    pub fn set_enabled(
        &self,
        id: String,
        enabled: bool,
        now_ms: i64,
    ) -> Result<ScheduleTaskView, ScheduleRuntimeError> {
        self.store
            .set_enabled(&id, enabled, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Returns tasks whose planned time has arrived.
    ///
    /// # Errors
    /// Returns an error when storage cannot read.
    pub fn due(&self, now_ms: i64) -> Result<Vec<ScheduleTaskView>, ScheduleRuntimeError> {
        self.store
            .due(now_ms)
            .map(|tasks| tasks.into_iter().map(Into::into).collect())
            .map_err(map_error)
    }

    /// Claims a timed occurrence, including missed/overlap policy.
    ///
    /// # Errors
    /// Returns an error when the task is disabled or not due.
    pub fn claim_due(
        &self,
        id: String,
        now_ms: i64,
    ) -> Result<ScheduleRunView, ScheduleRuntimeError> {
        self.store
            .claim_due(&id, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Starts an owner-requested run, even if future timed runs are disabled.
    ///
    /// # Errors
    /// Returns an error when required fields are missing or another run is active.
    pub fn run_now(
        &self,
        id: String,
        now_ms: i64,
    ) -> Result<ScheduleRunView, ScheduleRuntimeError> {
        self.store
            .run_now(&id, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Records a pause, completion, stop, block, or failure.
    ///
    /// # Errors
    /// Returns an error when the run is already terminal or unknown.
    pub fn finish_run(
        &self,
        run_id: String,
        status: String,
        reason: Option<String>,
        session_id: Option<String>,
        now_ms: i64,
    ) -> Result<ScheduleRunView, ScheduleRuntimeError> {
        self.store
            .finish_run(&run_id, parse_status(&status)?, reason, session_id, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Stops an active run record. Android also interrupts the live runner.
    ///
    /// # Errors
    /// Returns an error when no active run exists.
    pub fn stop(&self, id: String, now_ms: i64) -> Result<ScheduleRunView, ScheduleRuntimeError> {
        self.store
            .stop(&id, now_ms)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Lists the task's history, newest first.
    ///
    /// # Errors
    /// Returns an error when the task is unknown.
    pub fn history(&self, id: String) -> Result<Vec<ScheduleRunView>, ScheduleRuntimeError> {
        self.store
            .history(&id)
            .map(|runs| runs.into_iter().map(Into::into).collect())
            .map_err(map_error)
    }

    /// Returns ten local starter templates.
    #[must_use]
    pub fn templates(&self) -> Vec<ScheduleTemplateView> {
        templates()
            .into_iter()
            .map(|item| ScheduleTemplateView {
                id: item.id.to_owned(),
                version: item.version,
                title: item.title.to_owned(),
                description: item.description.to_owned(),
                required_capability: item.required_capability.to_owned(),
            })
            .collect()
    }

    /// Creates a disabled copy of a template.
    ///
    /// # Errors
    /// Returns an error when the catalog ID is unknown.
    pub fn create_from_template(
        &self,
        id: String,
    ) -> Result<ScheduleTaskView, ScheduleRuntimeError> {
        self.store
            .create_from_template(&id)
            .map(Into::into)
            .map_err(map_error)
    }

    /// Recovers runs interrupted by process death.
    ///
    /// # Errors
    /// Returns an error when storage cannot write.
    pub fn recover_interrupted(&self, now_ms: i64) -> Result<u64, ScheduleRuntimeError> {
        self.store
            .recover_interrupted(now_ms)
            .and_then(|count| u64::try_from(count).map_err(|_| ScheduleError::Invalid("run count")))
            .map_err(map_error)
    }
}

fn parse_status(value: &str) -> Result<RunStatus, ScheduleRuntimeError> {
    match value.to_ascii_lowercase().as_str() {
        "waiting_approval" => Ok(RunStatus::WaitingApproval),
        "blocked" => Ok(RunStatus::Blocked),
        "failed" => Ok(RunStatus::Failed),
        "completed" => Ok(RunStatus::Completed),
        "stopped" => Ok(RunStatus::Stopped),
        "missed" => Ok(RunStatus::Missed),
        _ => Err(ScheduleRuntimeError::Invalid),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err passes the owned error"
)]
fn map_error(error: ScheduleError) -> ScheduleRuntimeError {
    match error {
        ScheduleError::NotFound => ScheduleRuntimeError::NotFound,
        ScheduleError::Invalid(_) => ScheduleRuntimeError::Invalid,
        ScheduleError::AlreadyRunning => ScheduleRuntimeError::AlreadyRunning,
        ScheduleError::Disabled => ScheduleRuntimeError::Disabled,
        ScheduleError::RunEnded => ScheduleRuntimeError::RunEnded,
        ScheduleError::Io(_) | ScheduleError::Json(_) => ScheduleRuntimeError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_runtime_enables_claims_and_records_a_run() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = ScheduleRuntime::new(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(runtime.templates().len(), 10);
        assert!(runtime.templates().iter().all(|item| item.version == 1));
        let copied = runtime
            .create_from_template("ci-failure-digest".into())
            .unwrap();
        assert!(!copied.enabled);
        assert_eq!(
            copied.draft.template_id.as_deref(),
            Some("ci-failure-digest")
        );
        let draft = ScheduleDraftView {
            template_id: None,
            title: "Briefing".into(),
            prompt: "Summarize the project".into(),
            project_id: "project-1".into(),
            provider: "OPEN_AI".into(),
            model_id: "model-1".into(),
            frequency: "daily".into(),
            hour: 9,
            minute: 0,
            day_of_week: None,
            time_zone_id: "Africa/Kampala".into(),
            requires_network: true,
            permission_mode: "bypass".into(),
            max_spend_minor: Some(500),
        };
        let task = runtime.create(draft).unwrap();
        assert!(!task.enabled);
        assert_eq!(task.draft.permission_mode, "bypass");
        let task = runtime
            .set_enabled(task.id, true, 1_780_000_000_000)
            .unwrap();
        let due = task.next_run_at_ms.unwrap();
        assert_eq!(runtime.due(due).unwrap().len(), 1);
        let run = runtime.claim_due(task.id.clone(), due).unwrap();
        assert_eq!(run.status, "running");
        let ended = runtime
            .finish_run(
                run.id,
                "completed".into(),
                None,
                Some("session-1".into()),
                due + 1000,
            )
            .unwrap();
        assert_eq!(ended.session_id.as_deref(), Some("session-1"));
        assert_eq!(runtime.history(task.id).unwrap().len(), 1);
    }
}
