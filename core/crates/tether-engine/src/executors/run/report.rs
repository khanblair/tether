//! Conversion from native executor reports.

use super::super::{RunReport, RunStatus};

pub(super) fn report_from_runner<T: IntoRunReport>(report: T, output: String) -> RunReport {
    let mut converted = report.into_run_report();
    converted.output = output;
    converted
}

/// Converts a native runner report to the common run report.
pub(super) trait IntoRunReport {
    fn into_run_report(self) -> RunReport;
}

impl IntoRunReport for tether_sandbox::RunReport {
    fn into_run_report(self) -> RunReport {
        RunReport {
            status: match self.outcome {
                tether_sandbox::RunOutcome::Exited(code) => RunStatus::Exited(code),
                tether_sandbox::RunOutcome::TimedOut => RunStatus::TimedOut,
                tether_sandbox::RunOutcome::Cancelled => RunStatus::Cancelled,
                tether_sandbox::RunOutcome::OutOfMemory => RunStatus::OutOfMemory,
                tether_sandbox::RunOutcome::Trapped(_) => RunStatus::Exited(1),
            },
            output: String::new(),
            duration: self.elapsed,
            output_truncated: self.output_truncated,
        }
    }
}

impl IntoRunReport for tether_linux::LinuxRunReport {
    fn into_run_report(self) -> RunReport {
        RunReport {
            status: match self.outcome {
                tether_linux::RunOutcome::Exited(code) | tether_linux::RunOutcome::Killed(code) => {
                    RunStatus::Exited(code)
                }
                tether_linux::RunOutcome::TimedOut => RunStatus::TimedOut,
                tether_linux::RunOutcome::Cancelled => RunStatus::Cancelled,
            },
            output: String::new(),
            duration: self.elapsed,
            output_truncated: self.output_truncated,
        }
    }
}
