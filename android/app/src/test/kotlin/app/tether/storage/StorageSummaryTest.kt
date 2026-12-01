package app.tether.storage

import app.tether.settings.StorageUsage
import org.junit.Assert.assertEquals
import org.junit.Test

class StorageSummaryTest {
    private val usage =
        StorageUsage(
            database = 2L,
            workspaces = 1_000L,
            checkpointBlobs = 30L,
            updateCache = 400L,
            secrets = 5L,
            memory = 6L,
            skills = 7L,
            vault = 8L,
            crashReport = 9L,
            linux = 500L,
            runtimes = 600L,
            stagingCaches = 40L,
        )

    @Test
    fun each_category_row_carries_its_size() {
        val rows = storageRows(usage).associate { it.category to it.bytes }

        assertEquals(1_000L, rows[StorageCategory.Projects])
        assertEquals(2L, rows[StorageCategory.Sessions])
        assertEquals(21L, rows[StorageCategory.MemoryVaultSkills])
        assertEquals(500L, rows[StorageCategory.LinuxMode])
        assertEquals(600L, rows[StorageCategory.SandboxPacks])
        assertEquals(440L, rows[StorageCategory.Caches])
        assertEquals(30L, rows[StorageCategory.RewindData])
        assertEquals(5L, rows[StorageCategory.Keys])
    }

    @Test
    fun the_badges_group_the_rows_by_who_owns_the_data() {
        val badges = storageRows(usage).associate { it.category to it.badge }

        assertEquals(StorageBadge.YourData, badges[StorageCategory.Projects])
        assertEquals(StorageBadge.YourData, badges[StorageCategory.Sessions])
        assertEquals(StorageBadge.YourData, badges[StorageCategory.MemoryVaultSkills])
        assertEquals(StorageBadge.Rebuildable, badges[StorageCategory.LinuxMode])
        assertEquals(StorageBadge.Rebuildable, badges[StorageCategory.SandboxPacks])
        assertEquals(StorageBadge.Rebuildable, badges[StorageCategory.Caches])
        assertEquals(StorageBadge.Optional, badges[StorageCategory.RewindData])
        assertEquals(StorageBadge.ContainsKeys, badges[StorageCategory.Keys])
    }

    @Test
    fun the_rows_add_up_to_the_total_minus_the_crash_report() {
        val rowSum = storageRows(usage).sumOf { it.bytes }

        assertEquals(usage.total - usage.crashReport, rowSum)
    }

    @Test
    fun an_empty_usage_gives_zero_rows() {
        val rows = storageRows(StorageUsage(0L, 0L, 0L, 0L))

        assertEquals(8, rows.size)
        assertEquals(0L, rows.sumOf { it.bytes })
    }
}
