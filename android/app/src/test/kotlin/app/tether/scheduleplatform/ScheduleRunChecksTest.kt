package app.tether.scheduleplatform

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ScheduleRunChecksTest {
    @Test
    fun unknown_provider_is_the_first_failure_and_nothing_else_is_read() {
        val reads = mutableListOf<String>()
        val reason =
            providerBlockReason(
                providerKnown = false,
                projectFound = { reads.add("project") },
                hasKey = { reads.add("key") },
                modelRunnable = { reads.add("model") },
            )
        assertEquals("Provider is unavailable", reason)
        assertEquals(emptyList<String>(), reads)
    }

    @Test
    fun missing_project_is_reported_before_the_key_is_read() {
        val reads = mutableListOf<String>()
        val reason =
            providerBlockReason(
                providerKnown = true,
                projectFound = { false },
                hasKey = { reads.add("key") },
                modelRunnable = { true },
            )
        assertEquals("Project is unavailable", reason)
        assertEquals(emptyList<String>(), reads)
    }

    @Test
    fun missing_key_is_reported_before_the_model() {
        val reason =
            providerBlockReason(
                providerKnown = true,
                projectFound = { true },
                hasKey = { false },
                modelRunnable = { false },
            )
        assertEquals("Provider key is unavailable", reason)
    }

    @Test
    fun model_that_cannot_run_the_task_is_reported_last() {
        val reason =
            providerBlockReason(
                providerKnown = true,
                projectFound = { true },
                hasKey = { true },
                modelRunnable = { false },
            )
        assertEquals("Model cannot run this task", reason)
    }

    @Test
    fun github_capability_blocks_only_when_not_signed_in() {
        assertEquals(
            "GitHub connection is unavailable",
            capabilityBlockReason("GitHub", githubSignedIn = { false }, ciReady = { true }),
        )
        assertNull(
            capabilityBlockReason("GitHub", githubSignedIn = { true }, ciReady = { false }),
        )
    }

    @Test
    fun ci_capability_blocks_only_when_ci_is_not_ready() {
        assertEquals(
            "CI is unavailable for this project",
            capabilityBlockReason("CI", githubSignedIn = { false }, ciReady = { false }),
        )
    }

    @Test
    fun a_task_without_the_capability_does_not_read_its_status() {
        val reads = mutableListOf<String>()
        val reason =
            capabilityBlockReason(
                capability = "",
                githubSignedIn = { reads.add("github") && false },
                ciReady = { reads.add("ci") && false },
            )
        assertNull(reason)
        assertEquals(emptyList<String>(), reads)
    }

    @Test
    fun network_is_required_only_when_the_task_asks_for_it() {
        assertEquals("Network is unavailable", networkBlockReason(true) { false })
        assertNull(networkBlockReason(true) { true })
        assertNull(networkBlockReason(false) { false })
    }

    @Test
    fun a_run_on_battery_is_not_blocked_by_any_check() {
        // The checks take no power or charging input. A scheduled run may use battery power.
        assertNull(
            providerBlockReason(
                providerKnown = true,
                projectFound = { true },
                hasKey = { true },
                modelRunnable = { true },
            ),
        )
        assertNull(capabilityBlockReason("", githubSignedIn = { false }, ciReady = { false }))
        assertNull(networkBlockReason(false) { false })
    }
}
