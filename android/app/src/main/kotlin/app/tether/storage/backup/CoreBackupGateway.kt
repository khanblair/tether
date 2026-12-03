package app.tether.storage.backup

import app.tether.core.generated.BackupOptionsView
import app.tether.core.generated.BackupPreviewView
import app.tether.core.generated.BackupProjectView
import app.tether.core.generated.BackupRuntime
import app.tether.core.generated.BackupRuntimeException
import app.tether.core.generated.BackupSummaryView
import app.tether.core.generated.InternalException
import app.tether.core.generated.RestorePlanView
import app.tether.storage.toLongClamped

/**
 * The backup calls over the core's [BackupRuntime]. The runtime is built on first use, which is
 * off the main thread. Generated types stop here; the screens see only the plain types.
 */
class CoreBackupGateway(
    private val runtime: Lazy<BackupRuntime>,
) : BackupGateway {
    override fun createBackup(
        destPath: String,
        request: BackupRequest,
    ): BackupSummary =
        call {
            val options =
                BackupOptionsView(
                    projectIds = request.projectIds,
                    includeHistory = request.includeHistory,
                    passphrase = request.passphrase,
                )
            runtime.value.createBackup(destPath, options).toPlain()
        }

    override fun inspectBackup(
        path: String,
        passphrase: String?,
    ): BackupPreview =
        call {
            runtime.value.inspectBackup(path, passphrase).toPlain()
        }

    override fun stageRestore(
        path: String,
        passphrase: String?,
        selection: List<String>?,
    ): RestorePlan =
        call {
            runtime.value.stageRestore(path, passphrase, selection).toPlain()
        }

    override fun cancelStagedRestore() = call { runtime.value.cancelStagedRestore() }

    private fun <T> call(block: () -> T): T =
        try {
            block()
        } catch (error: BackupRuntimeException) {
            throw BackupFailureException(error.failure(), error)
        } catch (error: InternalException) {
            throw BackupFailureException(BackupFailure.Other, error)
        }
}

/** Maps each core error to the plain failure the screens show. */
internal fun BackupRuntimeException.failure(): BackupFailure =
    when (this) {
        is BackupRuntimeException.InvalidPath -> BackupFailure.InvalidPath
        is BackupRuntimeException.InvalidSelection -> BackupFailure.InvalidSelection
        is BackupRuntimeException.NotABackup -> BackupFailure.NotABackup
        is BackupRuntimeException.WrongPassphrase -> BackupFailure.WrongPassphrase
        is BackupRuntimeException.PassphraseRequired -> BackupFailure.PassphraseRequired
        is BackupRuntimeException.Corrupt -> BackupFailure.Corrupt
        is BackupRuntimeException.UnsupportedSchema -> BackupFailure.UnsupportedSchema
        is BackupRuntimeException.Busy -> BackupFailure.Busy
        is BackupRuntimeException.NoPendingRestore -> BackupFailure.NoPendingRestore
        is BackupRuntimeException.Io -> BackupFailure.Io
    }

private fun BackupSummaryView.toPlain() =
    BackupSummary(
        bytes = bytes.toLongClamped(),
        files = files.toLongClamped(),
        encrypted = encrypted,
        projectCount = projectCount.toLongClamped(),
        sessionCount = sessionCount.toLongClamped(),
        messageCount = messageCount.toLongClamped(),
    )

private fun BackupPreviewView.toPlain() =
    BackupPreview(
        createdAtMs = createdAtMs,
        appVersion = appVersion,
        schemaVersion = schemaVersion.toLong(),
        projects = projects.map { it.toPlain() },
        sessionCount = sessionCount.toLongClamped(),
        messageCount = messageCount.toLongClamped(),
        encrypted = encrypted,
        missingKeys = missingKeys,
    )

private fun RestorePlanView.toPlain() =
    RestorePlan(
        projects = projects.map { it.toPlain() },
        sessionCount = sessionCount.toLongClamped(),
        messageCount = messageCount.toLongClamped(),
    )

private fun BackupProjectView.toPlain() =
    BackupProject(projectId = projectId, name = name, bytes = bytes.toLongClamped())
