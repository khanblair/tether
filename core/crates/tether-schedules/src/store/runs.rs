//! Run claims, completion, stop, and crash recovery.

use ulid::Ulid;

use super::{DELAYED_MS, MAX_MISSED_MS, ScheduleStore, find_task_mut};
use crate::{Run, RunStatus, ScheduleError, next_occurrence};

impl ScheduleStore {
    /// Claims one timed occurrence, recording overlap or excessive delay as missed.
    ///
    /// # Errors
    /// Returns an error when the task is disabled, not due, or storage fails.
    pub fn claim_due(&self, id: &str, now_ms: i64) -> Result<Run, ScheduleError> {
        self.start_run(id, now_ms, true)
    }

    /// Starts one run at the owner's explicit request, including on a disabled draft.
    ///
    /// # Errors
    /// Returns an error when required fields are missing or another run is active.
    pub fn run_now(&self, id: &str, now_ms: i64) -> Result<Run, ScheduleError> {
        self.start_run(id, now_ms, false)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "claiming a due run is one atomic state transition"
    )]
    #[expect(
        clippy::excessive_nesting,
        reason = "timed run guards stay within the atomic transaction"
    )]
    fn start_run(&self, id: &str, now_ms: i64, timed: bool) -> Result<Run, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let task = find_task_mut(&mut database, id)?;
        task.draft.validate_for_run()?;
        let scheduled_at_ms = if timed {
            if !task.enabled {
                return Err(ScheduleError::Disabled);
            }
            let scheduled = task.next_run_at_ms.ok_or(ScheduleError::Disabled)?;
            if scheduled > now_ms {
                return Err(ScheduleError::Invalid("not due"));
            }
            task.next_run_at_ms = Some(next_occurrence(
                &task.draft.recurrence,
                &task.draft.time_zone_id,
                now_ms,
            )?);
            scheduled
        } else {
            now_ms
        };
        let missed =
            timed && (task.running_run_id.is_some() || now_ms - scheduled_at_ms > MAX_MISSED_MS);
        if !timed && task.running_run_id.is_some() {
            return Err(ScheduleError::AlreadyRunning);
        }
        let status = if missed {
            RunStatus::Missed
        } else if timed && now_ms - scheduled_at_ms > DELAYED_MS {
            RunStatus::Delayed
        } else {
            RunStatus::Running
        };
        let run = Run {
            id: Ulid::generate().to_string(),
            task_id: id.to_owned(),
            status,
            scheduled_at_ms,
            started_at_ms: (!missed).then_some(now_ms),
            finished_at_ms: missed.then_some(now_ms),
            reason: if missed {
                Some("The scheduled time was missed or another run was active".to_owned())
            } else if status == RunStatus::Delayed {
                Some(format!(
                    "Android delivered this run {} minutes late",
                    (now_ms - scheduled_at_ms) / 60_000
                ))
            } else {
                None
            },
            session_id: None,
        };
        task.last_run_at_ms = Some(now_ms);
        task.last_status = Some(status);
        if !missed {
            task.running_run_id = Some(run.id.clone());
        }
        database.runs.push(run.clone());
        self.write(&database)?;
        Ok(run)
    }

    /// Updates a run as paused, completed, blocked, stopped, or failed.
    ///
    /// # Errors
    /// Returns an error when the run is absent or already terminal.
    #[expect(
        clippy::too_many_arguments,
        reason = "run completion writes one durable outcome"
    )]
    pub fn finish_run(
        &self,
        run_id: &str,
        status: RunStatus,
        reason: Option<String>,
        session_id: Option<String>,
        now_ms: i64,
    ) -> Result<Run, ScheduleError> {
        if matches!(
            status,
            RunStatus::Queued | RunStatus::Running | RunStatus::Delayed
        ) {
            return Err(ScheduleError::Invalid("terminal status"));
        }
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let run = database
            .runs
            .iter_mut()
            .find(|run| run.id == run_id)
            .ok_or(ScheduleError::NotFound)?;
        if !run.status.active() {
            return Err(ScheduleError::RunEnded);
        }
        run.status = status;
        run.reason = reason
            .map(|value| value.chars().take(256).collect())
            .or_else(|| {
                run.reason
                    .take()
                    .filter(|previous| previous.contains("late"))
            });
        run.session_id = session_id.or_else(|| run.session_id.take());
        if status != RunStatus::WaitingApproval {
            run.finished_at_ms = Some(now_ms);
        }
        let saved = run.clone();
        let task = find_task_mut(&mut database, &saved.task_id)?;
        task.last_status = Some(status);
        if status != RunStatus::WaitingApproval {
            task.running_run_id = None;
        }
        self.write(&database)?;
        Ok(saved)
    }

    /// Stops an active run and records its stop time. Android also interrupts the live session.
    ///
    /// # Errors
    /// Returns an error when the task or active run is absent.
    pub fn stop(&self, id: &str, now_ms: i64) -> Result<Run, ScheduleError> {
        let task = self.get(id)?;
        let run_id = task.running_run_id.ok_or(ScheduleError::NotFound)?;
        self.finish_run(
            &run_id,
            RunStatus::Stopped,
            Some("Stopped by user".into()),
            None,
            now_ms,
        )
    }

    /// Marks runs interrupted by process death so they do not block later occurrences forever.
    /// Approval pauses retain their session link for the user to review.
    ///
    /// # Errors
    /// Returns an error when storage cannot read or write.
    #[expect(
        clippy::excessive_nesting,
        reason = "recovery updates each run and its owning task together"
    )]
    pub fn recover_interrupted(&self, now_ms: i64) -> Result<usize, ScheduleError> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut database = self.read()?;
        let mut count = 0;
        for run in &mut database.runs {
            if matches!(
                run.status,
                RunStatus::Queued | RunStatus::Running | RunStatus::Delayed
            ) {
                run.status = RunStatus::Failed;
                run.reason = Some("App stopped before the run finished".into());
                run.finished_at_ms = Some(now_ms);
                if let Some(task) = database
                    .tasks
                    .iter_mut()
                    .find(|task| task.id == run.task_id)
                {
                    task.running_run_id = None;
                    task.last_status = Some(RunStatus::Failed);
                }
                count += 1;
            }
        }
        if count > 0 {
            self.write(&database)?;
        }
        Ok(count)
    }
}
