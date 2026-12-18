package app.tether.updates

import app.tether.core.generated.ReleaseView
import app.tether.core.generated.UpdateCheckView
import app.tether.core.generated.UpdaterException

/** Converts the core release to the model shown by the update screens. */
internal fun summaryOf(view: ReleaseView) =
    ReleaseSummary(
        version = view.version,
        notes = view.notes,
        publishedAt = view.publishedAt,
        apkSizeBytes = view.apkSizeBytes.toLong(),
    )

/** The state after a finished check: up to date, or a newer release with its notes. */
internal fun UpdatesUiState.afterCheck(view: UpdateCheckView): UpdatesUiState =
    when (view) {
        is UpdateCheckView.UpToDate ->
            copy(
                phase = UpdatePhase.UpToDate,
                release = null,
                knownNewerVersion = null,
                problem = null,
            )
        is UpdateCheckView.Available ->
            copy(
                phase = UpdatePhase.Available,
                release = summaryOf(view.release),
                knownNewerVersion = null,
                problem = null,
            )
    }

/**
 * The state after the person cancelled the download: back at the offer, with the sheet kept hidden.
 * The person chose Cancel on the About card or the bell, so the offer must not open over it.
 */
internal fun UpdatesUiState.afterCancel(): UpdatesUiState =
    copy(phase = UpdatePhase.Available, promptHiddenPhase = UpdatePhase.Available)

/** Maps core update failures to screen problems. */
internal fun problemFor(failure: Throwable): UpdateProblem =
    when (failure) {
        is UpdaterException.Network -> UpdateProblem.Network
        is UpdaterException.Unavailable -> UpdateProblem.NothingPublished
        is UpdaterException.Checksum -> UpdateProblem.ChecksumMismatch
        is UpdaterException.TooLarge -> UpdateProblem.TooLarge
        is UpdaterException.Storage -> UpdateProblem.Storage
        else -> UpdateProblem.BadResponse
    }

/** Maps package installer failures to screen problems. */
internal fun problemFor(failure: InstallFailure): UpdateProblem =
    when (failure) {
        InstallFailure.Cancelled -> UpdateProblem.InstallDeclined
        InstallFailure.Blocked -> UpdateProblem.InstallBlocked
        InstallFailure.Conflict -> UpdateProblem.InstallConflict
        InstallFailure.Incompatible -> UpdateProblem.InstallIncompatible
        InstallFailure.Invalid -> UpdateProblem.InstallInvalid
        InstallFailure.Storage -> UpdateProblem.InstallStorage
        InstallFailure.Other -> UpdateProblem.InstallFailed
    }
