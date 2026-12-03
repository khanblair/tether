package app.tether.session.cards

import app.tether.session.agent.CiJobUi
import app.tether.session.agent.CiRunProgressUi
import org.junit.Assert.assertEquals
import org.junit.Test

class CiRunProgressTest {
    @Test
    fun elapsed_time_uses_minutes_and_two_digit_seconds() {
        assertEquals("0:00", formatElapsed(0uL))
        assertEquals("1:12", formatElapsed(72_000uL))
        assertEquals("12:05", formatElapsed(725_000uL))
    }

    @Test
    fun job_conclusions_map_to_short_status_labels() {
        assertEquals(
            CiJobStatusLabel.Queued,
            CiJobUi("Build", "queued", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Running,
            CiJobUi("Build", "running", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Passed,
            CiJobUi("Build", "completed", "success").statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Failed,
            CiJobUi("Build", "completed", "failure").statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Cancelled,
            CiJobUi("Build", "completed", "skipped").statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Cancelled,
            CiJobUi("Build", "completed", "cancelled").statusLabel(),
        )
    }

    @Test
    fun pending_jobs_and_case_insensitive_conclusions_map_to_status_labels() {
        assertEquals(
            CiJobStatusLabel.Queued,
            CiJobUi("Build", "waiting", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Queued,
            CiJobUi("Build", "pending", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Queued,
            CiJobUi("Build", "requested", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Running,
            CiJobUi("Build", "in_progress", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Queued,
            CiJobUi("Build", "completed", null).statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Failed,
            CiJobUi("Build", "completed", "timed_out").statusLabel(),
        )
        assertEquals(
            CiJobStatusLabel.Passed,
            CiJobUi("Build", "completed", "SUCCESS").statusLabel(),
        )
    }

    @Test
    fun six_jobs_have_no_more_jobs_line() {
        val progress = progressWithJobs(jobCount = MAX_VISIBLE_CI_JOBS)

        assertEquals(MAX_VISIBLE_CI_JOBS, progress.jobListUi().visibleJobs.size)
        assertEquals(0, progress.jobListUi().remainingCount)
    }

    @Test
    fun seven_jobs_report_one_more_job() {
        val progress = progressWithJobs(jobCount = MAX_VISIBLE_CI_JOBS + 1)

        assertEquals(MAX_VISIBLE_CI_JOBS, progress.jobListUi().visibleJobs.size)
        assertEquals(1, progress.jobListUi().remainingCount)
    }

    private fun progressWithJobs(jobCount: Int) =
        CiRunProgressUi(
            runId = 1uL,
            status = "running",
            conclusion = null,
            elapsedMs = 0uL,
            attempt = 1u,
            jobs = List(jobCount) { index -> CiJobUi("Job $index", "queued", null) },
        )
}
