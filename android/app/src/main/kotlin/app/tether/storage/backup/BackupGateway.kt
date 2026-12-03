package app.tether.storage.backup

/**
 * The backup calls the screens need. Every call reads or writes files, so call it off the main
 * thread. Paths are plain local paths: the caller copies content URIs to the cache first. A
 * failed call throws [BackupFailureException].
 */
interface BackupGateway {
    /** Writes and checks a backup at [destPath]. */
    fun createBackup(
        destPath: String,
        request: BackupRequest,
    ): BackupSummary

    /** Checks the backup at [path] and lists what it holds. Encrypted files need [passphrase]. */
    fun inspectBackup(
        path: String,
        passphrase: String?,
    ): BackupPreview

    /**
     * Checks the backup and stages a restore without changing live data. [selection] lists the
     * project ids to restore, or null for all of them.
     */
    fun stageRestore(
        path: String,
        passphrase: String?,
        selection: List<String>?,
    ): RestorePlan

    /** Removes a staged restore. Nothing live changes. */
    fun cancelStagedRestore()
}
