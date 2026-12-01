package app.tether.storage

/**
 * A storage gateway in memory for the screen tests. Set the data before the call, and set
 * [failure] to make the next calls throw. Every call is counted by name in [calls].
 */
class FakeStorageGateway(
    var projects: List<ProjectStorage> = emptyList(),
    var savedRetention: Retention = Retention(checkpointDays = 30, historyDays = 0),
    var linux: LinuxStorage = LinuxStorage(0L, 0L, 0L, 0L),
    var packs: List<PackStorage> = emptyList(),
    var freed: StorageFreed = StorageFreed(bytesFreed = 0L, itemsRemoved = 0L),
    var deleteResult: DeleteProjectResult = DeleteProjectResult(0L, 0L),
    var retentionResult: RetentionResult = RetentionResult(0L, 0L, 0L),
    var pendingDeletes: Int = 0,
    var verifyResult: ArchiveVerify = ArchiveVerify(0L, 0L, "", emptyList()),
    var restoreResult: RestoreResult = RestoreResult(0L, 0L),
    var failure: StorageFailure? = null,
) : StorageGateway {
    /** The names of the calls made, in order. */
    val calls = mutableListOf<String>()

    /** The arguments of the last [deleteProject] call. */
    var lastDelete: Pair<String, DeleteFiles>? = null

    /** The arguments of the last [verifyProjectArchive] call. */
    var lastVerify: Triple<String, String, Boolean>? = null

    /** The project id and file name of the last [archiveProjectFiles] call. */
    var lastArchive: Pair<String, String>? = null

    /** The project id and zip path of the last [restoreProjectArchive] call. */
    var lastRestore: Pair<String, String>? = null

    /** The arguments of the last [removePack] call. */
    var lastPackRemoved: Pair<String, String?>? = null

    private fun <T> record(
        name: String,
        value: () -> T,
    ): T {
        calls += name
        failure?.let { throw StorageFailureException(it) }
        return value()
    }

    override fun projects(): List<ProjectStorage> = record("projects") { projects }

    override fun pruneUnusedRewindData(): StorageFreed = record("pruneUnusedRewindData") { freed }

    override fun deleteProject(
        projectId: String,
        files: DeleteFiles,
    ): DeleteProjectResult =
        record("deleteProject") {
            lastDelete = projectId to files
            projects = projects.filterNot { it.projectId == projectId }
            deleteResult
        }

    override fun finishPendingDeletes(): Int = record("finishPendingDeletes") { pendingDeletes }

    override fun retention(): Retention = record("retention") { savedRetention }

    override fun setRetention(retention: Retention) =
        record("setRetention") { savedRetention = retention }

    override fun applyRetention(nowMs: Long): RetentionResult =
        record("applyRetention") { retentionResult }

    override fun linuxUsage(): LinuxStorage = record("linuxUsage") { linux }

    override fun removeLinuxDownloadCache(): StorageFreed =
        record("removeLinuxDownloadCache") { freed }

    override fun removeLinuxPreviousRoot(): StorageFreed =
        record("removeLinuxPreviousRoot") { freed }

    override fun removeLinuxMode(): StorageFreed = record("removeLinuxMode") { freed }

    override fun packs(): List<PackStorage> = record("packs") { packs }

    override fun removePack(
        id: String,
        version: String?,
    ): StorageFreed =
        record("removePack") {
            lastPackRemoved = id to version
            freed
        }

    override fun prunePackVersions(): StorageFreed = record("prunePackVersions") { freed }

    override fun verifyProjectArchive(
        projectId: String,
        zipPath: String,
        includeIgnored: Boolean,
    ): ArchiveVerify =
        record("verifyProjectArchive") {
            lastVerify = Triple(projectId, zipPath, includeIgnored)
            verifyResult
        }

    override fun archiveProjectFiles(
        projectId: String,
        zipPath: String,
        zipName: String,
        includeIgnored: Boolean,
        nowMs: Long,
    ): StorageFreed =
        record("archiveProjectFiles") {
            lastArchive = projectId to zipName
            projects =
                projects.map {
                    if (it.projectId == projectId) {
                        it.copy(archivedName = zipName, archivedBytes = verifyResult.bytes)
                    } else {
                        it
                    }
                }
            freed
        }

    override fun restoreProjectArchive(
        projectId: String,
        zipPath: String,
    ): RestoreResult =
        record("restoreProjectArchive") {
            lastRestore = projectId to zipPath
            projects =
                projects.map {
                    if (it.projectId ==
                        projectId
                    ) {
                        it.copy(archivedName = null, archivedBytes = 0L)
                    } else {
                        it
                    }
                }
            restoreResult
        }

    override fun resetAllData(): StorageFreed = record("resetAllData") { freed }
}
