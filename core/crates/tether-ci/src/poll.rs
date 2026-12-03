use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::{CiClient, CiError, JobRef, RunRef};

const MAX_JOBS: usize = 50;
const MAX_JOB_NAME_CHARS: usize = 200;

/// States in the CI run state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiRunState {
    /// The command is being prepared.
    Preparing,
    /// The branch is being pushed.
    Pushing,
    /// GitHub accepted the dispatch.
    Dispatched,
    /// GitHub has queued the run.
    Queued,
    /// A job is running.
    InProgress,
    /// All jobs passed.
    Succeeded,
    /// A job failed or the run concluded otherwise.
    Failed,
    /// The run was cancelled.
    Cancelled,
    /// The polling deadline elapsed.
    TimedOut,
}

/// A job status sent with progress updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobProgress {
    /// Job name.
    pub name: String,
    /// GitHub job status.
    pub status: String,
    /// GitHub job conclusion.
    pub conclusion: Option<String>,
    /// Current or last running step.
    pub current_step: Option<String>,
}

/// One polling progress event for a workflow run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollProgress {
    /// Numeric GitHub run id.
    pub run_id: u64,
    /// GitHub run status.
    pub status: String,
    /// GitHub run conclusion.
    pub conclusion: Option<String>,
    /// Time spent polling this run.
    pub elapsed: Duration,
    /// Number of status polls completed.
    pub attempt: u32,
    /// Bounded jobs returned by the latest status poll.
    pub jobs: Vec<JobProgress>,
}

/// One polling progress event with job details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiProgress {
    /// State after reading the run.
    pub state: CiRunState,
    /// Current jobs.
    pub jobs: Vec<JobProgress>,
}

/// Polling limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollConfig {
    /// Maximum time spent polling, including queue time.
    pub timeout: Duration,
}

impl Default for PollConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30 * 60),
        }
    }
}

/// The completed run and its final jobs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiOutcome {
    /// Final state.
    pub state: CiRunState,
    /// Final run reference.
    pub run: RunRef,
    /// Final jobs.
    pub jobs: Vec<JobProgress>,
}

/// A clock-independent sleep seam for polling tests.
pub trait Sleeper: Send + Sync {
    /// Waits for one backoff interval.
    fn sleep<'a>(&'a self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
}

/// Maps GitHub run status and conclusion to the CI state machine.
#[must_use]
pub fn state_from_run(status: &str, conclusion: Option<&str>) -> CiRunState {
    match status {
        "queued" | "requested" | "waiting" | "pending" => CiRunState::Queued,
        "in_progress" => CiRunState::InProgress,
        "completed" => match conclusion {
            Some("success") => CiRunState::Succeeded,
            Some("cancelled") => CiRunState::Cancelled,
            Some("timed_out") => CiRunState::TimedOut,
            _ => CiRunState::Failed,
        },
        _ => CiRunState::Failed,
    }
}

/// Polls a workflow with bounded exponential backoff.
///
/// # Errors
/// Returns the first GitHub error, a timeout outcome, or cancellation.
#[expect(
    clippy::too_many_arguments,
    reason = "The polling contract exposes its client, clock seam, cancellation, and progress callback."
)]
pub async fn poll_run<F>(
    client: &CiClient,
    run: RunRef,
    config: PollConfig,
    sleeper: &dyn Sleeper,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<CiOutcome, CiError>
where
    F: FnMut(PollProgress),
{
    let started = Instant::now();
    let mut current = run;
    let mut attempt = 0;
    let mut last_state = None;
    let mut last_jobs = Vec::new();
    let mut delay = Duration::from_secs(10);
    loop {
        if cancel.is_cancelled() {
            report_progress(
                &mut on_progress,
                &current,
                started,
                attempt,
                last_jobs.clone(),
            );
            return Ok(
                terminal_cancel_outcome(client, current, CiRunState::Cancelled, last_jobs).await,
            );
        }
        if started.elapsed() >= config.timeout {
            return Ok(
                terminal_cancel_outcome(client, current, CiRunState::TimedOut, last_jobs).await,
            );
        }
        current = client.get_run(current.id).await?;
        attempt = attempt.saturating_add(1);
        let state = state_from_run(&current.status, current.conclusion.as_deref());
        let jobs = client.run_jobs(current.id).await?;
        let progress = bounded_jobs(&jobs);
        last_jobs = progress.clone();
        report_progress(
            &mut on_progress,
            &current,
            started,
            attempt,
            progress.clone(),
        );
        if last_state != Some(state) {
            delay = Duration::from_secs(10);
            last_state = Some(state);
        }
        if is_terminal(state) {
            return Ok(terminal_outcome(state, current, progress));
        }
        sleeper.sleep(delay).await;
        delay = next_delay(delay);
    }
}

fn bounded_jobs(jobs: &[JobRef]) -> Vec<JobProgress> {
    jobs.iter().take(MAX_JOBS).map(JobProgress::from).collect()
}

fn terminal_outcome(state: CiRunState, run: RunRef, jobs: Vec<JobProgress>) -> CiOutcome {
    CiOutcome { state, run, jobs }
}

async fn terminal_cancel_outcome(
    client: &CiClient,
    run: RunRef,
    state: CiRunState,
    jobs: Vec<JobProgress>,
) -> CiOutcome {
    drop(client.cancel_run(run.id).await);
    CiOutcome { state, run, jobs }
}

fn report_progress(
    on_progress: &mut impl FnMut(PollProgress),
    run: &RunRef,
    started: Instant,
    attempt: u32,
    jobs: Vec<JobProgress>,
) {
    on_progress(progress_event(run, started, attempt, jobs));
}

fn progress_event(
    run: &RunRef,
    started: Instant,
    attempt: u32,
    jobs: Vec<JobProgress>,
) -> PollProgress {
    PollProgress {
        run_id: run.id,
        status: run.status.clone(),
        conclusion: run.conclusion.clone(),
        elapsed: started.elapsed(),
        attempt,
        jobs,
    }
}

impl From<&JobRef> for JobProgress {
    fn from(job: &JobRef) -> Self {
        let current_step = job
            .steps
            .iter()
            .find(|step| step.status == "in_progress")
            .or_else(|| job.steps.last())
            .map(|step| step.name.clone());
        Self {
            name: job.name.chars().take(MAX_JOB_NAME_CHARS).collect(),
            status: normalized_job_status(&job.status),
            conclusion: job.conclusion.clone(),
            current_step,
        }
    }
}

fn normalized_job_status(status: &str) -> String {
    let status = if status == "in_progress" {
        "running"
    } else {
        status
    };
    status.to_owned()
}

fn is_terminal(state: CiRunState) -> bool {
    matches!(
        state,
        CiRunState::Succeeded | CiRunState::Failed | CiRunState::Cancelled | CiRunState::TimedOut
    )
}

fn next_delay(delay: Duration) -> Duration {
    let next = delay.mul_f64(1.5);
    next.min(Duration::from_secs(60))
}
