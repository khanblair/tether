package app.tether.memory

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.core.generated.ImportMode
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** The four things the screen can run. Only one runs at a time. */
enum class VaultSyncAction {
    Export,
    Import,
    Sync,
    Folder,
}

/** What a finished action says, as plain values. The screen turns them into words. */
sealed interface VaultSyncHeadline {
    /** The zip was written. */
    data object Exported : VaultSyncHeadline

    /** An import added [imported] notes, skipped [skipped], and kept [conflicts] copies. */
    data class Imported(
        val imported: Int,
        val skipped: Int,
        val conflicts: Int,
    ) : VaultSyncHeadline

    /** A sync copied [toPhone] notes to this phone and [toFolder] to the folder. */
    data class Synced(
        val toPhone: Int,
        val toFolder: Int,
        val conflicts: Int,
    ) : VaultSyncHeadline

    /** The action failed for [problem]. */
    data class Failed(
        val problem: VaultSyncProblem,
    ) : VaultSyncHeadline
}

/** The result line and the paths listed under a section after an action. */
data class VaultSyncReport(
    val headline: VaultSyncHeadline,
    val conflictPaths: List<String> = emptyList(),
    val rejectedPaths: List<String> = emptyList(),
)

/** The report for a finished export. */
fun exportReport(): VaultSyncReport = VaultSyncReport(VaultSyncHeadline.Exported)

/** The report for a finished import. The core gives a conflict count, not paths. */
fun importReport(summary: ImportSummary): VaultSyncReport =
    VaultSyncReport(
        headline =
            VaultSyncHeadline.Imported(
                imported = summary.imported,
                skipped = summary.skipped,
                conflicts = summary.conflicts,
            ),
        rejectedPaths = summary.rejected,
    )

/** The report for a finished sync. */
fun syncReport(summary: SyncSummary): VaultSyncReport =
    VaultSyncReport(
        headline =
            VaultSyncHeadline.Synced(
                toPhone = summary.copiedToPrivate.size,
                toFolder = summary.copiedToShared.size,
                conflicts = summary.conflicts.size,
            ),
        conflictPaths = summary.conflicts,
        rejectedPaths = summary.rejected,
    )

/** The report for an action that failed for [problem]. */
fun failedReport(problem: VaultSyncProblem): VaultSyncReport =
    VaultSyncReport(VaultSyncHeadline.Failed(problem))

/** The problem to show for a failure. Anything that is not a [VaultSyncFailure] is unavailable. */
fun Throwable.syncProblem(): VaultSyncProblem =
    (this as? VaultSyncFailure)?.problem ?: VaultSyncProblem.Unavailable

/** What the export and sync screen shows. */
@Immutable
data class VaultSyncUiState(
    val folder: VaultUri? = null,
    val folderName: String? = null,
    val working: VaultSyncAction? = null,
    val reports: Map<VaultSyncAction, VaultSyncReport> = emptyMap(),
)

/**
 * State holder for export, import, and folder sync. One action runs at a time: a tap while another
 * action runs is ignored. Each call runs on [io].
 */
class VaultSyncViewModel(
    private val gateway: VaultSyncGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(VaultSyncUiState())

    /** The screen state. */
    val state: StateFlow<VaultSyncUiState> = mutableState.asStateFlow()

    init {
        loadSavedFolder()
    }

    /** Writes the vault as a zip to [destination]. */
    fun exportTo(destination: VaultUri) {
        perform(VaultSyncAction.Export) {
            gateway.exportTo(destination)
            Outcome.Reported(exportReport())
        }
    }

    /** Merges the zip at [source] into the vault. */
    fun importFrom(source: VaultUri) {
        perform(VaultSyncAction.Import) {
            Outcome.Reported(importReport(gateway.importFrom(source, ImportMode.MERGE)))
        }
    }

    /** Syncs notes both ways with the saved folder. Does nothing when no folder is saved. */
    fun syncNow() {
        val folder = mutableState.value.folder ?: return
        perform(VaultSyncAction.Sync) {
            Outcome.Reported(syncReport(gateway.syncWith(folder)))
        }
    }

    /** Saves [tree] as the sync folder. The user still starts the sync. */
    fun chooseFolder(tree: VaultUri) {
        perform(VaultSyncAction.Folder) {
            gateway.saveFolder(tree)
            Outcome.FolderChanged(tree, gateway.folderName(tree))
        }
    }

    /** Forgets the saved folder. */
    fun stopSyncing() {
        perform(VaultSyncAction.Folder) {
            gateway.clearFolder()
            Outcome.FolderChanged(folder = null, name = null)
        }
    }

    private fun loadSavedFolder() {
        viewModelScope.launch {
            val saved =
                callCore(io) {
                    gateway.savedFolder()?.let { Outcome.FolderChanged(it, gateway.folderName(it)) }
                }.getOrNull()
            if (saved != null) showFolder(saved)
        }
    }

    /** Shows the saved folder at startup. It does not touch a running action. */
    private fun showFolder(saved: Outcome.FolderChanged) {
        mutableState.value =
            mutableState.value.copy(folder = saved.folder, folderName = saved.name)
    }

    /** Starts [work] unless an action is already running. The result replaces the state. */
    private fun perform(
        action: VaultSyncAction,
        work: () -> Outcome,
    ) {
        if (mutableState.value.working != null) return
        mutableState.value = mutableState.value.copy(working = action)
        viewModelScope.launch {
            val outcome =
                callCore(io, work).getOrElse { failure ->
                    Outcome.Reported(failedReport(failure.syncProblem()))
                }
            publish(action, outcome)
        }
    }

    private fun publish(
        action: VaultSyncAction,
        outcome: Outcome,
    ) {
        val current = mutableState.value
        mutableState.value =
            when (outcome) {
                is Outcome.Reported ->
                    current.copy(
                        working = null,
                        reports = current.reports + (reportKey(action) to outcome.report),
                    )
                is Outcome.FolderChanged ->
                    current.copy(
                        working = null,
                        folder = outcome.folder,
                        folderName = outcome.name,
                        reports = current.reports - VaultSyncAction.Sync,
                    )
            }
    }

    /** Folder failures show under the sync section, where the folder is used. */
    private fun reportKey(action: VaultSyncAction): VaultSyncAction =
        if (action == VaultSyncAction.Folder) VaultSyncAction.Sync else action

    /** What a finished action changes: a report for one section, or a new folder. */
    private sealed interface Outcome {
        data class Reported(
            val report: VaultSyncReport,
        ) : Outcome

        data class FolderChanged(
            val folder: VaultUri?,
            val name: String?,
        ) : Outcome
    }
}
