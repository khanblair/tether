package app.tether.storage

import app.tether.settings.StorageUsage

/** The rows of the storage screen that have a size of their own. The crash report is not one. */
enum class StorageCategory {
    Projects,
    Sessions,
    MemoryVaultSkills,
    LinuxMode,
    SandboxPacks,
    Caches,
    RewindData,
    Keys,
}

/** The badge that says what kind of data a row holds. */
enum class StorageBadge { YourData, Rebuildable, Optional, ContainsKeys }

/** One row of the storage screen: its category, its size, and its badge. */
data class StorageRow(
    val category: StorageCategory,
    val bytes: Long,
    val badge: StorageBadge,
)

/**
 * The category rows in screen order. The rows add up to the total minus the crash report, which
 * the screen shows as its own row.
 */
fun storageRows(usage: StorageUsage): List<StorageRow> =
    listOf(
        StorageRow(StorageCategory.Projects, usage.workspaces, StorageBadge.YourData),
        StorageRow(StorageCategory.Sessions, usage.database, StorageBadge.YourData),
        StorageRow(
            StorageCategory.MemoryVaultSkills,
            usage.memory + usage.vault + usage.skills,
            StorageBadge.YourData,
        ),
        StorageRow(StorageCategory.LinuxMode, usage.linux, StorageBadge.Rebuildable),
        StorageRow(StorageCategory.SandboxPacks, usage.runtimes, StorageBadge.Rebuildable),
        StorageRow(
            StorageCategory.Caches,
            usage.updateCache + usage.stagingCaches,
            StorageBadge.Rebuildable,
        ),
        StorageRow(StorageCategory.RewindData, usage.checkpointBlobs, StorageBadge.Optional),
        StorageRow(StorageCategory.Keys, usage.secrets, StorageBadge.ContainsKeys),
    )

/** One part of the storage bar. A null [category] is the merged "Other" part. */
data class BarSegment(
    val category: StorageCategory?,
    val bytes: Long,
)
