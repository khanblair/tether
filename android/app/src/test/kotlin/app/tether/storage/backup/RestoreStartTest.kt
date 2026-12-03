package app.tether.storage.backup

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RestoreStartTest {
    private val applied = RestoreApplied(recovered = false, projectCount = 2L)

    @Test
    fun the_start_call_passes_the_data_root_and_publishes_each_outcome() {
        val outcomes =
            listOf(
                RestoreStartOutcome.NothingPending,
                RestoreStartOutcome.Restored(applied),
                RestoreStartOutcome.Failed(BackupFailure.Corrupt),
            )
        outcomes.forEach { fake ->
            val holder = RestoreStartHolder()
            var seenRoot: String? = null
            val result =
                runRestoreAtStart("/data/files", holder) { root ->
                    seenRoot = root
                    fake
                }
            assertEquals("/data/files", seenRoot)
            assertEquals(fake, result)
            assertEquals(fake, holder.take())
        }
    }

    @Test
    fun the_holder_gives_the_outcome_once() {
        val holder = RestoreStartHolder()
        holder.publish(RestoreStartOutcome.Restored(applied))
        assertEquals(RestoreStartOutcome.Restored(applied), holder.take())
        assertNull(holder.take())
    }

    @Test
    fun a_newer_outcome_replaces_one_that_was_not_read() {
        val holder = RestoreStartHolder()
        holder.publish(RestoreStartOutcome.Failed(BackupFailure.Io))
        holder.publish(RestoreStartOutcome.Restored(applied))
        assertEquals(RestoreStartOutcome.Restored(applied), holder.take())
    }

    @Test
    fun nothing_pending_shows_no_banner() {
        assertNull(restoreBannerFor(RestoreStartOutcome.NothingPending))
    }

    @Test
    fun a_finished_restore_shows_the_finished_banner() {
        assertEquals(
            RestoreBanner.Finished,
            restoreBannerFor(RestoreStartOutcome.Restored(applied)),
        )
    }

    @Test
    fun a_failed_restore_shows_the_banner_with_its_reason() {
        assertEquals(
            RestoreBanner.Failed(BackupFailure.Corrupt),
            restoreBannerFor(RestoreStartOutcome.Failed(BackupFailure.Corrupt)),
        )
    }
}
