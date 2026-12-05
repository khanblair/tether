use super::{CiRuntime, CiRuntimeError};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tether_ci::{
    CiClient, CiRunState, DispatchInputs, PollConfig, Sleeper, parse_failures, poll_run, trim_log,
};
use tether_engine::executors::{CiExecutor, CiRunRequest, ExecutorError, RunReport, RunStatus};
use tether_engine::{CiLogResult, CiLogsRequest, CiRunService};
use tether_secrets::Secret;
use tether_types::{CoreEvent, SessionId, ToolCallId};
use tether_vcs::{PushRequest, RefUpdate, Repo, ReqwestHttpClient, ReqwestTransport, push};
use tokio_util::sync::CancellationToken;

#[path = "ci_service_prepare.rs"]
mod ci_service_prepare;
use ci_service_prepare::{PreparedRun, prepare_run};
impl CiRunService for CiRuntime {
    fn run<'a>(
        &'a self,
        request: CiRunRequest,
        setup: Option<String>,
        sink: Option<&'a dyn tether_engine::EventSink>,
    ) -> tether_engine::BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(async move { self.run_ci(request, setup, sink).await })
    }
    fn logs(
        &self,
        request: CiLogsRequest,
    ) -> tether_engine::BoxFuture<'_, Result<CiLogResult, String>> {
        Box::pin(async move { logs(self, request).await.map_err(|error| error.to_string()) })
    }
}
impl CiExecutor for CiRuntime {
    fn run<'a>(
        &'a self,
        request: CiRunRequest,
        sink: Option<&'a dyn tether_engine::EventSink>,
    ) -> tether_engine::BoxFuture<'a, Result<RunReport, ExecutorError>> {
        Box::pin(async move { self.run_ci(request, None, sink).await })
    }
}

impl CiRuntime {
    async fn run_ci(
        &self,
        request: CiRunRequest,
        setup: Option<String>,
        sink: Option<&dyn tether_engine::EventSink>,
    ) -> Result<RunReport, ExecutorError> {
        let started = Instant::now();
        let prepared = prepare_run(self, &request)?;
        let PreparedRun {
            root,
            repo,
            branch,
            remote_url,
            owner,
            repo_name,
        } = prepared;
        push_branch(
            repo,
            remote_url,
            branch.clone(),
            self.token().map_err(|error| failed(error.to_string()))?,
        )
        .await?;
        let client = self.client_for_repository(&owner, &repo_name)?;
        let outcome = dispatch_and_poll(
            CiTarget {
                client: &client,
                owner: &owner,
                repo: &repo_name,
                branch: &branch,
                session_id: &request.session_id,
                tool_call_id: &request.tool_call_id,
            },
            request.command,
            setup,
            request.cancel,
            sink,
        )
        .await?;
        let (trimmed, failures) = collect_logs(&client, &outcome, &root).await?;
        let duration = started.elapsed();
        let output = format_result(&outcome, &failures, &trimmed.text, duration);
        let status = run_status(outcome.state);
        Ok(RunReport {
            status,
            output,
            duration,
            output_truncated: trimmed.truncated,
        })
    }

    fn client_for_repository(
        &self,
        owner: &str,
        repo_name: &str,
    ) -> Result<CiClient, ExecutorError> {
        let http =
            Arc::new(ReqwestHttpClient::new().map_err(|_| failed("GitHub HTTP is unavailable"))?);
        Ok(CiClient::for_repository(
            http,
            self.token().map_err(|error| failed(error.to_string()))?,
            owner,
            repo_name,
        ))
    }
}
async fn push_branch(
    repo: Repo,
    remote_url: String,
    branch: String,
    token: Secret,
) -> Result<(), ExecutorError> {
    let transport =
        ReqwestTransport::new(token).map_err(|_| failed("GitHub transport is unavailable"))?;
    let push_request = PushRequest {
        remote_url,
        updates: vec![RefUpdate {
            src: Some(format!("refs/heads/{branch}")),
            dst: format!("refs/heads/{branch}"),
            force: false,
        }],
    };
    tokio::task::spawn_blocking(move || {
        push(
            &repo,
            &push_request,
            &transport,
            &SilentProgress,
            &tether_vcs::CancellationToken::new(),
        )
    })
    .await
    .map_err(|_| failed("push stopped"))?
    .map_err(|error| failed(error.to_string()))
    .map(|_| ())
}
struct CiTarget<'a> {
    client: &'a CiClient,
    owner: &'a str,
    repo: &'a str,
    branch: &'a str,
    session_id: &'a SessionId,
    tool_call_id: &'a ToolCallId,
}
async fn dispatch_and_poll(
    target: CiTarget<'_>,
    command: String,
    setup: Option<String>,
    cancel: CancellationToken,
    sink: Option<&dyn tether_engine::EventSink>,
) -> Result<tether_ci::CiOutcome, ExecutorError> {
    let request_id = format!(
        "tether-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    );
    let not_before = SystemTime::now();
    target
        .client
        .dispatch(
            target.owner,
            target.repo,
            target.branch,
            DispatchInputs {
                command,
                request_id: request_id.clone(),
                setup,
            },
        )
        .await
        .map_err(|error| failed(error.to_string()))?;
    let run = find_run_with_retry(&target, &request_id, not_before).await?;
    let poll_cancel = cancel.clone();
    poll_run(
        target.client,
        run,
        PollConfig::default(),
        &TokioSleeper,
        poll_cancel,
        |progress| {
            if !cancel.is_cancelled()
                && let Some(sink) = sink
            {
                sink.on_event(progress_event(
                    progress,
                    target.session_id,
                    target.tool_call_id,
                ));
            }
        },
    )
    .await
    .map_err(|error| failed(error.to_string()))
}
fn progress_event(
    progress: tether_ci::PollProgress,
    session_id: &SessionId,
    tool_call_id: &ToolCallId,
) -> CoreEvent {
    CoreEvent::CiRunProgress {
        session_id: session_id.clone(),
        tool_call_id: tool_call_id.clone(),
        run_id: progress.run_id,
        status: progress.status,
        conclusion: progress.conclusion,
        elapsed_ms: u64::try_from(progress.elapsed.as_millis()).unwrap_or(u64::MAX),
        attempt: progress.attempt,
        jobs: progress
            .jobs
            .into_iter()
            .map(|job| tether_types::CiJob {
                name: job.name,
                status: job.status,
                conclusion: job.conclusion,
            })
            .collect(),
    }
}
async fn find_run_with_retry(
    target: &CiTarget<'_>,
    request_id: &str,
    not_before: SystemTime,
) -> Result<tether_ci::RunRef, ExecutorError> {
    for _ in 0..60 {
        let found = target
            .client
            .find_run(
                target.owner,
                target.repo,
                target.branch,
                request_id,
                not_before,
            )
            .await
            .map_err(|error| failed(error.to_string()))?;
        let Some(run) = found else {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        return Ok(run);
    }
    Err(failed("GitHub Actions run was not found"))
}
async fn collect_logs(
    client: &CiClient,
    outcome: &tether_ci::CiOutcome,
    root: &Path,
) -> Result<(tether_ci::TrimmedLog, Vec<tether_ci::CiFailure>), ExecutorError> {
    let jobs = client
        .run_jobs(outcome.run.id)
        .await
        .map_err(|error| failed(error.to_string()))?;
    let failed_jobs = jobs
        .iter()
        .filter(|job| job.conclusion.as_deref() != Some("success"))
        .collect::<Vec<_>>();
    let jobs_to_read = if failed_jobs.is_empty() {
        jobs.iter().collect::<Vec<_>>()
    } else {
        failed_jobs
    };
    let mut raw = String::new();
    for job in jobs_to_read {
        let Ok(log) = client.job_log(job.id).await else {
            continue;
        };
        raw.push_str(&log);
        raw.push('\n');
    }
    let trimmed = trim_log(&raw, 12_000);
    let failures = parse_failures(&trimmed.text, &root.to_string_lossy());
    Ok((trimmed, failures))
}
pub(crate) async fn logs(
    runtime: &CiRuntime,
    request: CiLogsRequest,
) -> Result<CiLogResult, CiRuntimeError> {
    let project = runtime.project(&request.project_id)?;
    let (client, owner, repo) = runtime.client(&project)?;
    let run_id = if let Some(id) = request.run_id {
        id
    } else {
        let branch = Repo::open(runtime.root(&project))
            .map_err(|_| CiRuntimeError::Repository)?
            .current_branch()
            .map_err(|_| CiRuntimeError::Repository)?
            .ok_or(CiRuntimeError::Repository)?;
        client
            .list_runs(&owner, &repo, 20)
            .await
            .map_err(|error| map_error(&error))?
            .into_iter()
            .find(|run| run.branch == branch)
            .map(|run| run.id)
            .ok_or(CiRuntimeError::Repository)?
    };
    let jobs = client
        .run_jobs(run_id)
        .await
        .map_err(|error| map_error(&error))?;
    let mut raw = String::new();
    for job in jobs
        .into_iter()
        .filter(|job| request.job.as_deref().is_none_or(|name| name == job.name))
    {
        raw.push_str(
            &client
                .job_log(job.id)
                .await
                .map_err(|error| map_error(&error))?,
        );
        raw.push('\n');
    }
    let trimmed = trim_log(&raw, 12_000);
    Ok(CiLogResult {
        failures: parse_failures(&trimmed.text, &runtime.root(&project).to_string_lossy()),
        text: trimmed.text,
    })
}
struct SilentProgress;
impl tether_vcs::PushProgress for SilentProgress {
    fn update(&self, _phase: tether_vcs::PushPhase, _current: u64, _total: Option<u64>) {}
}
struct TokioSleeper;
impl Sleeper for TokioSleeper {
    fn sleep<'a>(
        &'a self,
        duration: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(tokio::time::sleep(duration))
    }
}
fn failed(error: impl Into<String>) -> ExecutorError {
    ExecutorError::Failed(error.into())
}
fn map_error(error: &tether_ci::CiError) -> CiRuntimeError {
    CiRuntimeError::Github {
        detail: error.to_string(),
    }
}
fn format_result(
    outcome: &tether_ci::CiOutcome,
    failures: &[tether_ci::CiFailure],
    log: &str,
    duration: Duration,
) -> String {
    let conclusion = match outcome.state {
        CiRunState::Succeeded => "success",
        CiRunState::Cancelled => "cancelled",
        CiRunState::TimedOut => "timed_out",
        _ => "failure",
    };
    let mut lines = vec![
        format!("run: {}", outcome.run.html_url),
        format!("conclusion: {conclusion}"),
        format!("duration: {}s", duration.as_secs()),
    ];
    lines.extend(failures.iter().map(|failure| {
        format!(
            "{}:{} {}",
            failure.file.as_deref().unwrap_or("unknown"),
            failure.line.unwrap_or_default(),
            failure.message
        )
    }));
    lines.push(log.into());
    lines.join("\n")
}

fn run_status(state: CiRunState) -> RunStatus {
    match state {
        CiRunState::Succeeded => RunStatus::Exited(0),
        CiRunState::Cancelled => RunStatus::Cancelled,
        CiRunState::TimedOut => RunStatus::TimedOut,
        _ => RunStatus::Exited(1),
    }
}
