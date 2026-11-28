package app.tether.memory

import app.tether.core.generated.VaultRuntimeException
import org.junit.Assert.assertEquals
import org.junit.Test

class VaultSyncReportTest {
    @Test
    fun an_import_report_counts_notes_skips_and_conflicts() {
        val report =
            importReport(
                ImportSummary(
                    imported = 4,
                    skipped = 1,
                    conflicts = 0,
                    rejected = listOf("bad.md"),
                ),
            )
        assertEquals(
            VaultSyncHeadline.Imported(imported = 4, skipped = 1, conflicts = 0),
            report.headline,
        )
        assertEquals(listOf("bad.md"), report.rejectedPaths)
        assertEquals(emptyList<String>(), report.conflictPaths)
    }

    @Test
    fun a_sync_report_counts_copies_each_way_and_lists_conflicts() {
        val report =
            syncReport(
                SyncSummary(
                    copiedToPrivate = listOf("a.md", "b.md", "c.md"),
                    copiedToShared = listOf("d.md", "e.md"),
                    conflicts = listOf("c.md"),
                    rejected = emptyList(),
                ),
            )
        assertEquals(
            VaultSyncHeadline.Synced(toPhone = 3, toFolder = 2, conflicts = 1),
            report.headline,
        )
        assertEquals(listOf("c.md"), report.conflictPaths)
    }

    @Test
    fun an_export_and_a_failure_have_their_own_headlines() {
        assertEquals(VaultSyncHeadline.Exported, exportReport().headline)
        assertEquals(
            VaultSyncHeadline.Failed(VaultSyncProblem.FolderUnavailable),
            failedReport(VaultSyncProblem.FolderUnavailable).headline,
        )
    }

    @Test
    fun core_errors_map_to_sync_problems() {
        assertMapped(VaultSyncProblem.InvalidArchive, VaultRuntimeException.Archive())
        assertMapped(VaultSyncProblem.InvalidArchive, VaultRuntimeException.InvalidNote())
        assertMapped(VaultSyncProblem.VaultNotEmpty, VaultRuntimeException.VaultNotEmpty())
        assertMapped(VaultSyncProblem.Cancelled, VaultRuntimeException.Cancelled())
        assertMapped(VaultSyncProblem.Unavailable, VaultRuntimeException.Unavailable())
        assertMapped(VaultSyncProblem.Unavailable, VaultRuntimeException.AppendOnly())
    }

    private fun assertMapped(
        expected: VaultSyncProblem,
        error: VaultRuntimeException,
    ) {
        assertEquals(expected, error.toSyncProblem())
    }

    @Test
    fun an_unavailable_core_error_during_a_sync_means_the_folder_failed() {
        assertEquals(
            VaultSyncProblem.FolderUnavailable,
            VaultRuntimeException.Unavailable().folderProblem(),
        )
        assertEquals(
            VaultSyncProblem.InvalidArchive,
            VaultRuntimeException.Archive().folderProblem(),
        )
    }

    @Test
    fun a_failure_that_is_not_a_sync_failure_counts_as_unavailable() {
        assertEquals(
            VaultSyncProblem.Unavailable,
            IllegalStateException("boom").syncProblem(),
        )
        assertEquals(
            VaultSyncProblem.InvalidArchive,
            VaultSyncFailure(VaultSyncProblem.InvalidArchive).syncProblem(),
        )
    }
}
