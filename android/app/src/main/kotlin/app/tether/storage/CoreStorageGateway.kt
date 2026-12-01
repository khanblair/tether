package app.tether.storage

import app.tether.core.generated.DeleteFilesView
import app.tether.core.generated.InternalException
import app.tether.core.generated.RemoveReportView
import app.tether.core.generated.RetentionView
import app.tether.core.generated.StorageException
import app.tether.core.generated.StorageRuntime

/**
 * The storage calls over the core's [StorageRuntime]. The runtime opens on the first call, which
 * is off the main thread. Generated types stop here; the screens see only the plain types.
 */
class CoreStorageGateway(
    private val runtime: Lazy<StorageRuntime>,
) : StorageGateway {
    override fun projects(): List<ProjectStorage> =
        call {
            runtime.value.projectStorage().map {
                ProjectStorage(
                    projectId = it.projectId,
                    name = it.name,
                    filesBytes = it.filesBytes.toLongClamped(),
                    sessionCount = it.sessionCount.toLongClamped(),
                    historyBytes = it.historyBytes.toLongClamped(),
                    inPrivateStorage = it.inPrivateStorage,
                    archivedName = it.archivedName,
                    archivedBytes = it.archivedBytes.toLongClamped(),
                )
            }
        }

    override fun pruneUnusedRewindData(): StorageFreed =
        call {
            val report = runtime.value.pruneBlobs()
            StorageFreed(report.bytesFreed.toLongClamped(), report.filesRemoved.toLongClamped())
        }

    override fun deleteProject(
        projectId: String,
        files: DeleteFiles,
    ): DeleteProjectResult =
        call {
            val view =
                if (files ==
                    DeleteFiles.Delete
                ) {
                    DeleteFilesView.DELETE
                } else {
                    DeleteFilesView.KEEP
                }
            val report = runtime.value.deleteProject(projectId, view)
            DeleteProjectResult(
                filesBytesFreed = report.filesBytesFreed.toLongClamped(),
                blobBytesFreed = report.blobBytesFreed.toLongClamped(),
            )
        }

    override fun finishPendingDeletes(): Int = call { runtime.value.finishPendingDeletes().toInt() }

    override fun retention(): Retention =
        call {
            val view = runtime.value.retention()
            Retention(view.checkpointDays.toInt(), view.historyDays.toInt())
        }

    override fun setRetention(retention: Retention) =
        call {
            runtime.value.setRetention(
                RetentionView(
                    checkpointDays = retention.checkpointDays.toUInt(),
                    historyDays = retention.historyDays.toUInt(),
                ),
            )
        }

    override fun applyRetention(nowMs: Long): RetentionResult =
        call {
            val report = runtime.value.applyRetention(nowMs)
            RetentionResult(
                checkpointsPruned = report.checkpointsPruned.toLongClamped(),
                blobBytesFreed = report.blobBytesFreed.toLongClamped(),
                sessionsDeleted = report.sessionsDeleted.toLongClamped(),
            )
        }

    override fun linuxUsage(): LinuxStorage =
        call {
            val view = runtime.value.linuxUsage()
            LinuxStorage(
                rootBytes = view.rootBytes.toLongClamped(),
                cacheBytes = view.cacheBytes.toLongClamped(),
                previousBytes = view.previousBytes.toLongClamped(),
                otherBytes = view.otherBytes.toLongClamped(),
            )
        }

    override fun removeLinuxDownloadCache(): StorageFreed =
        call {
            runtime.value.linuxRemoveDownloadCache().freed()
        }

    override fun removeLinuxPreviousRoot(): StorageFreed =
        call {
            runtime.value.linuxRemovePrevious().freed()
        }

    override fun removeLinuxMode(): StorageFreed = call { runtime.value.linuxRemoveAll().freed() }

    override fun packs(): List<PackStorage> =
        call {
            runtime.value.runtimePacksUsage().map {
                PackStorage(it.id, it.version, it.bytes.toLongClamped())
            }
        }

    override fun removePack(
        id: String,
        version: String?,
    ): StorageFreed = call { runtime.value.runtimePackRemove(id, version).freed() }

    override fun prunePackVersions(): StorageFreed =
        call {
            runtime.value.runtimePacksPruneOld().freed()
        }

    override fun verifyProjectArchive(
        projectId: String,
        zipPath: String,
        includeIgnored: Boolean,
    ): ArchiveVerify =
        call {
            val view = runtime.value.verifyProjectArchive(projectId, zipPath, includeIgnored)
            ArchiveVerify(
                files = view.files.toLongClamped(),
                bytes = view.bytes.toLongClamped(),
                sha256 = view.sha256,
                notArchived =
                    view.notArchived.map {
                        NotArchived(
                            it.path,
                            it.bytes.toLongClamped(),
                        )
                    },
            )
        }

    override fun archiveProjectFiles(
        projectId: String,
        zipPath: String,
        zipName: String,
        includeIgnored: Boolean,
        nowMs: Long,
    ): StorageFreed =
        call {
            val report =
                runtime.value.archiveProjectFiles(
                    projectId,
                    zipPath,
                    zipName,
                    includeIgnored,
                    nowMs,
                )
            StorageFreed(report.bytesFreed.toLongClamped(), itemsRemoved = 0L)
        }

    override fun restoreProjectArchive(
        projectId: String,
        zipPath: String,
    ): RestoreResult =
        call {
            val report = runtime.value.restoreProjectArchive(projectId, zipPath)
            RestoreResult(report.files.toLongClamped(), report.bytes.toLongClamped())
        }

    override fun resetAllData(): StorageFreed = call { runtime.value.resetAllData().freed() }

    private fun RemoveReportView.freed() =
        StorageFreed(bytesFreed.toLongClamped(), pathsRemoved.toLongClamped())

    private fun <T> call(block: () -> T): T =
        try {
            block()
        } catch (error: StorageException) {
            throw StorageFailureException(error.failure(), error)
        } catch (error: InternalException) {
            throw StorageFailureException(StorageFailure.Other, error)
        }
}

private fun StorageException.failure(): StorageFailure =
    when (this) {
        is StorageException.Busy -> StorageFailure.Busy
        is StorageException.NotFound -> StorageFailure.NotFound
        is StorageException.InvalidPath -> StorageFailure.InvalidPath
        is StorageException.InvalidSetting -> StorageFailure.InvalidSetting
        is StorageException.Unavailable -> StorageFailure.Unavailable
        is StorageException.ArchiveMismatch -> StorageFailure.ArchiveMismatch
        is StorageException.AlreadyArchived -> StorageFailure.AlreadyArchived
        is StorageException.NotArchived -> StorageFailure.NotArchived
        else -> StorageFailure.Other
    }

/** Byte counts come from the core as unsigned numbers; a phone never holds more than a Long. */
internal fun ULong.toLongClamped(): Long =
    if (this >
        Long.MAX_VALUE.toULong()
    ) {
        Long.MAX_VALUE
    } else {
        toLong()
    }
