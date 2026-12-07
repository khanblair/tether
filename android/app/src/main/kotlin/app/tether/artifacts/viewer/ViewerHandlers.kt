package app.tether.artifacts.viewer

/**
 * The actions of the viewer. Each one is a callback, so the screen does not need the view model.
 * [onRestore] gets the number of the version to restore, and [onOpenSession] gets the session id.
 */
@Suppress("LongParameterList") // One callback per action keeps the screen free of the view model.
class ViewerHandlers(
    val onSelectTab: (ViewerTab) -> Unit,
    val onEdit: () -> Unit,
    val onCancelEdit: () -> Unit,
    val onSave: () -> Unit,
    val onDraftChange: (String) -> Unit,
    val onReload: () -> Unit,
    val onCopy: () -> Unit,
    val onExport: () -> Unit,
    val onOpenVersions: () -> Unit,
    val onShowVersion: (Long) -> Unit,
    val onOpenSession: (String) -> Unit,
    val onDismissRefused: () -> Unit,
    val onRestore: (Long) -> Unit,
)
