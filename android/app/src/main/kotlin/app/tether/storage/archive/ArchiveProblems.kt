package app.tether.storage.archive

import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException

/**
 * Why archiving a project to a file stopped. Each value has one sentence, given by
 * [ArchiveProblem.messageRes] in `strings_storage_archive.xml`.
 */
enum class ArchiveProblem {
    /** A session runs in the project. */
    Busy,

    /** The project changed while the file was saved, so the file no longer matches it. */
    Changed,

    /** The saved copy, read back, does not match the checked zip. Nothing was removed. */
    NotChecked,

    /** Anything else. */
    Other,
}

/** Why restoring a project from a file stopped. */
enum class RestoreProblem {
    /** The picked file is not the zip this project was saved in. The project stays archived. */
    Mismatch,

    /** The project is not archived, so there is nothing to restore. */
    NotArchived,

    /** Anything else. */
    Other,
}

/** Maps a failed archive step to the problem the sheet shows. */
fun archiveProblemOf(error: Throwable): ArchiveProblem =
    when ((error as? StorageFailureException)?.failure) {
        StorageFailure.Busy -> ArchiveProblem.Busy
        StorageFailure.ArchiveMismatch -> ArchiveProblem.Changed
        else -> ArchiveProblem.Other
    }

/** Maps a failed restore call to the problem the sheet shows. */
fun restoreProblemOf(error: Throwable): RestoreProblem =
    when ((error as? StorageFailureException)?.failure) {
        StorageFailure.ArchiveMismatch -> RestoreProblem.Mismatch
        StorageFailure.NotArchived -> RestoreProblem.NotArchived
        else -> RestoreProblem.Other
    }
