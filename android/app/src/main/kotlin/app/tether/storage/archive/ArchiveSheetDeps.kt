package app.tether.storage.archive

import app.tether.projectarchive.ArchiveFiles
import app.tether.projectarchive.ProjectArchiveGateway
import app.tether.storage.StorageGateway

/**
 * What the archive and restore sheets need, handed in by the route. [showMessage] shows a
 * snackbar when a flow finishes.
 */
class ArchiveSheetDeps(
    val storage: StorageGateway,
    val projectArchive: ProjectArchiveGateway,
    val files: ArchiveFiles,
    val showMessage: (String) -> Unit,
)
