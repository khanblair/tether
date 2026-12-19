//! Atomic app-private persistence and run state transitions.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use ulid::Ulid;

use crate::{
    Frequency, PermissionMode, Recurrence, Run, ScheduleDraft, ScheduleError, ScheduleTask,
    next_occurrence, templates,
};

mod runs;

const FILE_NAME: &str = "schedules.json";
const CURRENT_DATABASE_VERSION: u32 = 1;
const MAX_MISSED_MS: i64 = 60 * 60 * 1000;
const DELAYED_MS: i64 = 5 * 60 * 1000;

#[derive(Serialize, Deserialize)]
struct Database {
    #[serde(default)]
    version: u32,
    tasks: Vec<ScheduleTask>,
    runs: Vec<Run>,
}

impl Default for Database {
    fn default() -> Self {
        Self {
            version: CURRENT_DATABASE_VERSION,
            tasks: Vec::new(),
            runs: Vec::new(),
        }
    }
}

/// Durable local task definitions and run history.
pub struct ScheduleStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl ScheduleStore {
    /// Opens or creates the private task file.
    ///
    /// # Errors
    /// Returns an error when storage is unavailable or malformed.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ScheduleError> {
        fs::create_dir_all(root.as_ref())?;
        let path = root.as_ref().join(FILE_NAME);
        if !path.exists() {
            fs::write(&path, serde_json::to_vec(&Database::default())?)?;
        }
        let store = Self {
            path,
            lock: Mutex::new(()),
        };
        let mut database = store.read()?;
        if database.version < CURRENT_DATABASE_VERSION {
            migrate_database(&mut database);
            store.write(&database)?;
        }
        Ok(store)
    }

    /// Lists tasks in title order.
    ///
    /// # Errors
    /// Returns an error when storage cannot read.
    pub fn list(&self) -> Result<Vec<ScheduleTask>, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut tasks = self.read()?.tasks;
        tasks.sort_by_key(|task| task.draft.title.clone());
        Ok(tasks)
    }

    /// Loads one task.
    ///
    /// # Errors
    /// Returns an error when the ID is unknown or storage cannot read.
    pub fn get(&self, id: &str) -> Result<ScheduleTask, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.read()?
            .tasks
            .into_iter()
            .find(|task| task.id == id)
            .ok_or(ScheduleError::NotFound)
    }

    /// Creates a disabled task draft.
    ///
    /// # Errors
    /// Returns an error when the definition is invalid or storage cannot write.
    pub fn create(&self, draft: ScheduleDraft) -> Result<ScheduleTask, ScheduleError> {
        draft.validate()?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let task = ScheduleTask {
            id: Ulid::generate().to_string(),
            draft,
            enabled: false,
            next_run_at_ms: None,
            last_run_at_ms: None,
            last_status: None,
            running_run_id: None,
        };
        database.tasks.push(task.clone());
        self.write(&database)?;
        Ok(task)
    }

    /// Changes a task definition while preserving its identity and run history.
    ///
    /// # Errors
    /// Returns an error when the task is active or the new definition is invalid.
    pub fn update(
        &self,
        id: &str,
        draft: ScheduleDraft,
        now_ms: i64,
    ) -> Result<ScheduleTask, ScheduleError> {
        draft.validate()?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let task = find_task_mut(&mut database, id)?;
        if task.running_run_id.is_some() {
            return Err(ScheduleError::AlreadyRunning);
        }
        if task.enabled {
            draft.validate_for_run()?;
        }
        task.next_run_at_ms = if task.enabled {
            Some(next_occurrence(
                &draft.recurrence,
                &draft.time_zone_id,
                now_ms,
            )?)
        } else {
            None
        };
        task.draft = draft;
        let saved = task.clone();
        self.write(&database)?;
        Ok(saved)
    }

    /// Deletes a task and its history when it is not running.
    ///
    /// # Errors
    /// Returns an error when the ID is unknown or a run is active.
    pub fn delete(&self, id: &str) -> Result<(), ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let task = database
            .tasks
            .iter()
            .find(|task| task.id == id)
            .ok_or(ScheduleError::NotFound)?;
        if task.running_run_id.is_some() {
            return Err(ScheduleError::AlreadyRunning);
        }
        database.tasks.retain(|task| task.id != id);
        database.runs.retain(|run| run.task_id != id);
        self.write(&database)
    }

    /// Enables or disables future timed runs; a running turn remains separately stoppable.
    ///
    /// # Errors
    /// Returns an error when enabling an incomplete draft or storage cannot write.
    pub fn set_enabled(
        &self,
        id: &str,
        enabled: bool,
        now_ms: i64,
    ) -> Result<ScheduleTask, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let task = find_task_mut(&mut database, id)?;
        if enabled {
            task.draft.validate_for_run()?;
            task.next_run_at_ms = Some(next_occurrence(
                &task.draft.recurrence,
                &task.draft.time_zone_id,
                now_ms,
            )?);
        } else {
            task.next_run_at_ms = None;
        }
        task.enabled = enabled;
        let saved = task.clone();
        self.write(&database)?;
        Ok(saved)
    }

    /// Returns enabled tasks whose next occurrence has arrived.
    ///
    /// # Errors
    /// Returns an error when storage cannot read.
    pub fn due(&self, now_ms: i64) -> Result<Vec<ScheduleTask>, ScheduleError> {
        Ok(self
            .list()?
            .into_iter()
            .filter(|task| task.enabled && task.next_run_at_ms.is_some_and(|at| at <= now_ms))
            .collect())
    }

    /// Lists a task's run history, newest first.
    ///
    /// # Errors
    /// Returns an error when the task is unknown or storage cannot read.
    pub fn history(&self, id: &str) -> Result<Vec<Run>, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let database = self.read()?;
        if !database.tasks.iter().any(|task| task.id == id) {
            return Err(ScheduleError::NotFound);
        }
        let mut runs: Vec<_> = database
            .runs
            .into_iter()
            .filter(|run| run.task_id == id)
            .collect();
        runs.sort_by_key(|run| std::cmp::Reverse(run.scheduled_at_ms));
        Ok(runs)
    }

    /// Copies a catalog item into a disabled local draft.
    ///
    /// # Errors
    /// Returns an error when the template ID is unknown or storage cannot write.
    pub fn create_from_template(&self, id: &str) -> Result<ScheduleTask, ScheduleError> {
        let template = templates()
            .into_iter()
            .find(|template| template.id == id)
            .ok_or(ScheduleError::NotFound)?;
        self.create(ScheduleDraft {
            template_id: Some(id.to_owned()),
            title: template.title.to_owned(),
            prompt: template.prompt.to_owned(),
            project_id: String::new(),
            provider: String::new(),
            model_id: String::new(),
            recurrence: Recurrence {
                frequency: if id.starts_with("weekly-") {
                    Frequency::Weekly
                } else {
                    Frequency::Daily
                },
                hour: 9,
                minute: 0,
                day_of_week: id.starts_with("weekly-").then_some(1),
            },
            time_zone_id: "UTC".into(),
            requires_network: template.required_capability.contains("network")
                || template.required_capability.contains("GitHub"),
            permission_mode: PermissionMode::Bypass,
            max_spend_minor: None,
        })
    }

    fn read(&self) -> Result<Database, ScheduleError> {
        Ok(serde_json::from_slice(&fs::read(&self.path)?)?)
    }

    fn write(&self, database: &Database) -> Result<(), ScheduleError> {
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec(database)?)?;
        fs::rename(temporary, &self.path)?;
        Ok(())
    }
}

fn migrate_database(database: &mut Database) {
    for task in &mut database.tasks {
        if task.draft.permission_mode == PermissionMode::Ask {
            task.draft.permission_mode = PermissionMode::Bypass;
        }
    }
    database.version = CURRENT_DATABASE_VERSION;
}

fn find_task_mut<'a>(
    database: &'a mut Database,
    id: &str,
) -> Result<&'a mut ScheduleTask, ScheduleError> {
    database
        .tasks
        .iter_mut()
        .find(|task| task.id == id)
        .ok_or(ScheduleError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RunStatus;
    use jiff::Timestamp;

    fn draft() -> ScheduleDraft {
        ScheduleDraft {
            template_id: None,
            title: "Briefing".into(),
            prompt: "Summarize the project".into(),
            project_id: "project-1".into(),
            provider: "OPENAI".into(),
            model_id: "test-model".into(),
            recurrence: Recurrence {
                frequency: Frequency::Daily,
                hour: 9,
                minute: 0,
                day_of_week: None,
            },
            time_zone_id: "Africa/Kampala".into(),
            requires_network: true,
            permission_mode: PermissionMode::Ask,
            max_spend_minor: Some(500),
        }
    }

    #[test]
    fn disabled_until_enabled_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let created = store.create(draft()).unwrap();
        assert!(!created.enabled);
        assert_eq!(created.next_run_at_ms, None);
        let enabled = store
            .set_enabled(&created.id, true, 1_780_000_000_000)
            .unwrap();
        assert!(enabled.next_run_at_ms.is_some());
        drop(store);
        assert_eq!(
            ScheduleStore::open(dir.path())
                .unwrap()
                .get(&created.id)
                .unwrap(),
            enabled
        );
    }

    #[test]
    fn due_run_records_delay_overlap_and_completion() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let task = store.create(draft()).unwrap();
        let enabled = store
            .set_enabled(&task.id, true, 1_780_000_000_000)
            .unwrap();
        let due = enabled.next_run_at_ms.unwrap();
        let first = store.claim_due(&task.id, due + DELAYED_MS + 1).unwrap();
        assert_eq!(first.status, RunStatus::Delayed);
        let next = store.get(&task.id).unwrap().next_run_at_ms.unwrap();
        let overlap = store.claim_due(&task.id, next).unwrap();
        assert_eq!(overlap.status, RunStatus::Missed);
        let ended = store
            .finish_run(
                &first.id,
                RunStatus::Completed,
                None,
                Some("s1".into()),
                next,
            )
            .unwrap();
        assert_eq!(ended.session_id.as_deref(), Some("s1"));
        assert!(
            ended
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("late"))
        );
        assert!(store.get(&task.id).unwrap().running_run_id.is_none());
    }

    #[test]
    fn approval_stop_keeps_related_session_link() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let task = store.create(draft()).unwrap();
        let run = store.run_now(&task.id, 1_780_000_000_000).unwrap();
        store
            .finish_run(
                &run.id,
                RunStatus::WaitingApproval,
                Some("Approval required".into()),
                Some("session-1".into()),
                1_780_000_000_100,
            )
            .unwrap();
        let stopped = store.stop(&task.id, 1_780_000_000_200).unwrap();
        assert_eq!(stopped.session_id.as_deref(), Some("session-1"));
    }

    #[test]
    fn templates_make_disabled_drafts() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        assert_eq!(templates().len(), 10);
        for template in templates() {
            let task = store.create_from_template(template.id).unwrap();
            let another = store.create_from_template(template.id).unwrap();
            assert!(!task.enabled);
            assert_eq!(task.draft.project_id, "");
            assert_eq!(task.draft.template_id.as_deref(), Some(template.id));
            assert_ne!(task.id, another.id);
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the migration fixture keeps the version-0 JSON shape explicit"
    )]
    fn v0_ask_tasks_migrate_once_and_preserve_later_ask_choice() {
        let dir = tempfile::tempdir().unwrap();
        let v0 = r#"{
            "tasks": [
                {
                    "id": "ask-task",
                    "draft": {
                        "title": "Ask",
                        "prompt": "Prompt",
                        "project_id": "project-1",
                        "provider": "provider",
                        "model_id": "model",
                        "recurrence": {"frequency": "daily", "hour": 9, "minute": 0, "day_of_week": null},
                        "time_zone_id": "UTC",
                        "requires_network": false,
                        "permission_mode": "ask",
                        "max_spend_minor": null
                    },
                    "enabled": false,
                    "next_run_at_ms": null,
                    "last_run_at_ms": null,
                    "last_status": null,
                    "running_run_id": null
                },
                {
                    "id": "plan-task",
                    "draft": {
                        "title": "Plan",
                        "prompt": "Prompt",
                        "project_id": "project-1",
                        "provider": "provider",
                        "model_id": "model",
                        "recurrence": {"frequency": "daily", "hour": 9, "minute": 0, "day_of_week": null},
                        "time_zone_id": "UTC",
                        "requires_network": false,
                        "permission_mode": "plan",
                        "max_spend_minor": null
                    },
                    "enabled": false,
                    "next_run_at_ms": null,
                    "last_run_at_ms": null,
                    "last_status": null,
                    "running_run_id": null
                },
                {
                    "id": "accept-edits-task",
                    "draft": {
                        "title": "Accept edits",
                        "prompt": "Prompt",
                        "project_id": "project-1",
                        "provider": "provider",
                        "model_id": "model",
                        "recurrence": {"frequency": "daily", "hour": 9, "minute": 0, "day_of_week": null},
                        "time_zone_id": "UTC",
                        "requires_network": false,
                        "permission_mode": "accept_edits",
                        "max_spend_minor": null
                    },
                    "enabled": false,
                    "next_run_at_ms": null,
                    "last_run_at_ms": null,
                    "last_status": null,
                    "running_run_id": null
                }
            ],
            "runs": []
        }"#;
        fs::write(dir.path().join(FILE_NAME), v0).unwrap();

        let store = ScheduleStore::open(dir.path()).unwrap();
        assert_eq!(
            store.get("ask-task").unwrap().draft.permission_mode,
            PermissionMode::Bypass
        );
        assert_eq!(
            store.get("plan-task").unwrap().draft.permission_mode,
            PermissionMode::Plan
        );
        assert_eq!(
            store
                .get("accept-edits-task")
                .unwrap()
                .draft
                .permission_mode,
            PermissionMode::AcceptEdits
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join(FILE_NAME)).unwrap()).unwrap();
        assert_eq!(saved["version"], 1);

        let mut ask_draft = store.get("ask-task").unwrap().draft;
        ask_draft.permission_mode = PermissionMode::Ask;
        store.update("ask-task", ask_draft, 0).unwrap();
        drop(store);

        let reopened = ScheduleStore::open(dir.path()).unwrap();
        assert_eq!(
            reopened.get("ask-task").unwrap().draft.permission_mode,
            PermissionMode::Ask
        );
        let saved_again: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join(FILE_NAME)).unwrap()).unwrap();
        assert_eq!(saved_again["version"], 1);
    }

    #[test]
    fn template_drafts_start_in_bypass() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();

        let task = store
            .create_from_template("daily-project-briefing")
            .unwrap();

        assert_eq!(task.draft.permission_mode, PermissionMode::Bypass);
    }

    #[test]
    fn recover_interrupted_frees_the_task_for_the_next_occurrence() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let task = store.create(draft()).unwrap();
        let enabled = store
            .set_enabled(&task.id, true, 1_780_000_000_000)
            .unwrap();
        let first_due = enabled.next_run_at_ms.unwrap();
        let first = store.claim_due(&task.id, first_due).unwrap();
        assert_eq!(first.status, RunStatus::Running);
        // Simulate process death: drop the store and reopen the same files.
        drop(store);
        let store = ScheduleStore::open(dir.path()).unwrap();
        assert_eq!(store.recover_interrupted(first_due + 1000).unwrap(), 1);
        let recovered = store.get(&task.id).unwrap();
        assert!(recovered.running_run_id.is_none());
        assert_eq!(recovered.last_status, Some(RunStatus::Failed));
        let history = store.history(&task.id).unwrap();
        assert_eq!(history[0].status, RunStatus::Failed);
        assert!(
            history[0]
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("App stopped"))
        );
        let next_due = recovered.next_run_at_ms.unwrap();
        let next = store.claim_due(&task.id, next_due).unwrap();
        assert_eq!(next.status, RunStatus::Running);
        assert_ne!(next.id, first.id);
    }

    #[test]
    fn time_zone_change_keeps_the_local_hour() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let now = 1_780_000_000_000;
        let task = store.create(draft()).unwrap();
        let kampala = store.set_enabled(&task.id, true, now).unwrap();
        let mut moved = draft();
        moved.time_zone_id = "Asia/Tokyo".into();
        let tokyo = store.update(&task.id, moved, now).unwrap();
        let kampala_next = kampala.next_run_at_ms.unwrap();
        let tokyo_next = tokyo.next_run_at_ms.unwrap();
        // Kampala is UTC+3 and Tokyo is UTC+9, so 09:00 in Tokyo is six hours earlier in UTC.
        assert_eq!(kampala_next - tokyo_next, 6 * 60 * 60 * 1000);
        for (instant, zone) in [(kampala_next, "Africa/Kampala"), (tokyo_next, "Asia/Tokyo")] {
            let local = Timestamp::from_millisecond(instant)
                .unwrap()
                .in_tz(zone)
                .unwrap();
            assert_eq!(local.hour(), 9);
        }
    }

    #[test]
    fn disabling_keeps_an_active_run_stoppable_and_claims_nothing_more() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScheduleStore::open(dir.path()).unwrap();
        let task = store.create(draft()).unwrap();
        let enabled = store
            .set_enabled(&task.id, true, 1_780_000_000_000)
            .unwrap();
        let due = enabled.next_run_at_ms.unwrap();
        let run = store.claim_due(&task.id, due).unwrap();
        let disabled = store.set_enabled(&task.id, false, due + 1000).unwrap();
        assert!(!disabled.enabled);
        assert_eq!(disabled.next_run_at_ms, None);
        assert_eq!(disabled.running_run_id.as_deref(), Some(run.id.as_str()));
        assert_eq!(
            store.history(&task.id).unwrap()[0].status,
            RunStatus::Running
        );
        let later_due = due + 2 * 60 * 60 * 1000;
        assert!(matches!(
            store.claim_due(&task.id, later_due),
            Err(ScheduleError::Disabled)
        ));
        let stopped = store.stop(&task.id, due + 2000).unwrap();
        assert_eq!(stopped.status, RunStatus::Stopped);
        assert!(store.get(&task.id).unwrap().running_run_id.is_none());
    }
}
