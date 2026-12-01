package app.tether.storage.projects

import app.tether.storage.FakeStorageGateway
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageGateway
import org.junit.Assert.assertEquals
import org.junit.Test

class StorageStartupTest {
    private val fake = FakeStorageGateway()

    /** A gateway whose finishPendingDeletes always fails; every other call goes to [fake]. */
    private fun failingFirstStep(): StorageGateway =
        object : StorageGateway by fake {
            override fun finishPendingDeletes(): Int {
                fake.calls += "finishPendingDeletes"
                throw StorageFailureException(StorageFailure.Other)
            }
        }

    @Test
    fun the_start_up_cleanup_finishes_deletes_then_applies_retention() {
        StorageStartup.run(fake, nowMs = 42L)

        assertEquals(listOf("finishPendingDeletes", "applyRetention"), fake.calls)
    }

    @Test
    fun a_failing_first_step_does_not_stop_the_second() {
        val failures = mutableListOf<Exception>()

        StorageStartup.run(failingFirstStep(), nowMs = 42L) { failures += it }

        assertEquals(listOf("finishPendingDeletes", "applyRetention"), fake.calls)
        assertEquals(1, failures.size)
    }

    @Test
    fun every_failure_is_contained_and_reported() {
        fake.failure = StorageFailure.Unavailable
        val failures = mutableListOf<Exception>()

        StorageStartup.run(fake, nowMs = 42L) { failures += it }

        assertEquals(listOf("finishPendingDeletes", "applyRetention"), fake.calls)
        assertEquals(2, failures.size)
    }

    @Test
    fun the_rewind_prune_is_ignored_when_it_fails() {
        fake.failure = StorageFailure.Other
        var reported = 0

        pruneRewindQuietly(fake) { reported++ }

        assertEquals(listOf("pruneUnusedRewindData"), fake.calls)
        assertEquals(1, reported)
    }

    @Test
    fun the_rewind_prune_runs_when_nothing_fails() {
        pruneRewindQuietly(fake)

        assertEquals(listOf("pruneUnusedRewindData"), fake.calls)
    }
}
