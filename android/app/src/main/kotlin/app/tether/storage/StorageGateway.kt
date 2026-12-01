package app.tether.storage

/**
 * What the storage screens need from the core: sizes, deletes, retention, and removing Linux mode
 * and sandbox packs. Every call touches the disk or the database, so call it off the main thread.
 * A failed call throws [StorageFailureException]. The screens use these plain types, not the
 * generated ones, so they can be tested with a fake gateway.
 */
interface StorageGateway {
    /** Every project with the space its files and its history take. */
    fun projects(): List<ProjectStorage>

    /** Removes checkpoint snapshots that no checkpoint refers to. */
    fun pruneUnusedRewindData(): StorageFreed

    /** Deletes a project. A running session in it makes this fail with [StorageFailure.Busy]. */
    fun deleteProject(
        projectId: String,
        files: DeleteFiles,
    ): DeleteProjectResult

    /** Finishes project deletes that a killed app left behind. Run it once at app start. */
    fun finishPendingDeletes(): Int

    /** The saved retention choices. */
    fun retention(): Retention

    /** Saves the retention choices. Only the values in the option lists are accepted. */
    fun setRetention(retention: Retention)

    /** Applies the retention choices now. Run it once at app start. */
    fun applyRetention(nowMs: Long): RetentionResult

    /** The space Linux mode takes, by part. */
    fun linuxUsage(): LinuxStorage

    /** Removes the downloaded root filesystem image. Linux mode keeps working. */
    fun removeLinuxDownloadCache(): StorageFreed

    /** Removes the previous root filesystem kept after an update. */
    fun removeLinuxPreviousRoot(): StorageFreed

    /** Removes Linux mode completely. The caller makes sure nothing is running in it first. */
    fun removeLinuxMode(): StorageFreed

    /** Every installed sandbox pack version with its size. */
    fun packs(): List<PackStorage>

    /** Removes one version of a pack, or the whole pack when [version] is null. */
    fun removePack(
        id: String,
        version: String?,
    ): StorageFreed

    /** Removes every pack version except the newest of each pack. */
    fun prunePackVersions(): StorageFreed

    /**
     * Checks that the zip at [zipPath] holds every file of the project, byte for byte. Fails with
     * [StorageFailure.ArchiveMismatch] for the first file that is missing or different. The result
     * lists what the zip does not hold and what removing the project folder would delete.
     */
    fun verifyProjectArchive(
        projectId: String,
        zipPath: String,
        includeIgnored: Boolean,
    ): ArchiveVerify

    /**
     * Checks the zip again, then removes the project's files and marks the project archived. The
     * history stays. [zipName] is the name shown to the user for the file they saved.
     */
    fun archiveProjectFiles(
        projectId: String,
        zipPath: String,
        zipName: String,
        includeIgnored: Boolean,
        nowMs: Long,
    ): StorageFreed

    /** Puts an archived project's files back from the saved zip at [zipPath]. */
    fun restoreProjectArchive(
        projectId: String,
        zipPath: String,
    ): RestoreResult

    /**
     * Deletes the app's private files and database. The caller then clears the caches and the
     * Keystore entries and ends the app. Projects in a folder outside the app stay.
     */
    fun resetAllData(): StorageFreed
}

/** One project's storage. [filesBytes] is its folder, [historyBytes] its saved messages. */
data class ProjectStorage(
    val projectId: String,
    val name: String,
    val filesBytes: Long,
    val sessionCount: Long,
    val historyBytes: Long,
    val inPrivateStorage: Boolean,
    /** The name of the file the project was archived to, or null when it is not archived. */
    val archivedName: String? = null,
    val archivedBytes: Long = 0L,
) {
    /** Whether the project's files were archived to a file and removed from the phone. */
    val isArchived: Boolean get() = archivedName != null

    /** Files plus history. */
    val totalBytes: Long get() = filesBytes + historyBytes
}

/** What a delete or prune gave back. */
data class StorageFreed(
    val bytesFreed: Long,
    val itemsRemoved: Long,
)

/** Whether deleting a project also deletes its folder. */
enum class DeleteFiles { Delete, Keep }

/** What deleting a project gave back. */
data class DeleteProjectResult(
    val filesBytesFreed: Long,
    val blobBytesFreed: Long,
) {
    /** Everything that came back. */
    val totalFreed: Long get() = filesBytesFreed + blobBytesFreed
}

/** How long to keep Rewind data and chat history. Zero days means keep it for ever. */
data class Retention(
    val checkpointDays: Int,
    val historyDays: Int,
)

/** What applying the retention choices removed. */
data class RetentionResult(
    val checkpointsPruned: Long,
    val blobBytesFreed: Long,
    val sessionsDeleted: Long,
)

/** The space Linux mode takes, by part. */
data class LinuxStorage(
    val rootBytes: Long,
    val cacheBytes: Long,
    val previousBytes: Long,
    val otherBytes: Long,
) {
    /** Every part together. */
    val totalBytes: Long get() = rootBytes + cacheBytes + previousBytes + otherBytes
}

/** One installed sandbox pack version. */
data class PackStorage(
    val id: String,
    val version: String,
    val bytes: Long,
)

/** A top-level entry of a project that a zip does not hold. */
data class NotArchived(
    val path: String,
    val bytes: Long,
)

/** What checking a project zip found. [sha256] is the hash of the zip file. */
data class ArchiveVerify(
    val files: Long,
    val bytes: Long,
    val sha256: String,
    val notArchived: List<NotArchived>,
)

/** What putting an archived project back restored. */
data class RestoreResult(
    val files: Long,
    val bytes: Long,
)

/** Why a storage call failed. */
enum class StorageFailure {
    /** A session is running in the project. */
    Busy,
    NotFound,
    InvalidPath,
    InvalidSetting,
    Unavailable,

    /** The zip does not hold the project's files, or is not the archive that was saved. */
    ArchiveMismatch,
    AlreadyArchived,
    NotArchived,
    Other,
}

/** A storage call that failed. [failure] says why; [cause] is the core's own error. */
class StorageFailureException(
    val failure: StorageFailure,
    cause: Throwable? = null,
) : Exception(failure.name, cause)

/** The Rewind data choices, in days. Zero is for ever. */
val CHECKPOINT_RETENTION_OPTIONS: List<Int> = listOf(7, 14, 30, 90, 0)

/** The chat history choices, in days. Zero is for ever. */
val HISTORY_RETENTION_OPTIONS: List<Int> = listOf(0, 90, 180, 365)
