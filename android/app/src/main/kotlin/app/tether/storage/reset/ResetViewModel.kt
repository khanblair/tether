package app.tether.storage.reset

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * What the delete-all section shows. [busy] while the reset runs. [failed] after a failure, which
 * keeps the sheet open for another try. [closing] once everything is deleted and the process is
 * about to end. [folders] are the project folders outside the app, and [deleteFolders] is the
 * person's choice to delete them too. It starts off each time the sheet opens, so a reset keeps
 * them unless asked. [foldersTried] is true once a reset that included folders has started, so a
 * failure can say some folders may already be gone.
 */
data class ResetUiState(
    val busy: Boolean = false,
    val failed: Boolean = false,
    val closing: Boolean = false,
    val folders: List<OutsideFolder> = emptyList(),
    val deleteFolders: Boolean = false,
    val foldersTried: Boolean = false,
)

/**
 * Runs the app data reset when the user confirms. Only [confirm] starts it: opening or closing
 * the sheet never does. The reset runs on [io].
 */
class ResetViewModel(
    private val reset: AppDataReset,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ResetUiState())

    /** The screen state. */
    val state: StateFlow<ResetUiState> = mutableState.asStateFlow()

    /** Reads the project folders outside the app, with the switch off. Run when the sheet opens. */
    fun loadFolders() {
        mutableState.update { it.copy(deleteFolders = false) }
        readFolders()
    }

    private fun readFolders() {
        viewModelScope.launch {
            val folders =
                withContext(io) { runCatching { reset.outsideFolders() }.getOrDefault(emptyList()) }
            mutableState.update {
                it.copy(folders = folders, deleteFolders = it.deleteFolders && folders.isNotEmpty())
            }
        }
    }

    /** Sets whether the outside project folders are deleted too. */
    fun setDeleteFolders(on: Boolean) {
        mutableState.update { it.copy(deleteFolders = on && it.folders.isNotEmpty()) }
    }

    /** Starts the reset. Ignored while one runs or after the app has started closing. */
    fun confirm() {
        val current = mutableState.value
        if (current.busy || current.closing) return
        val ids = current.folders.filter { current.deleteFolders }.map(OutsideFolder::projectId)
        mutableState.update {
            it.copy(busy = true, failed = false, foldersTried = ids.isNotEmpty())
        }
        viewModelScope.launch {
            val result = withContext(io) { reset.reset(ids) }
            mutableState.update {
                when (result) {
                    is ResetResult.Done -> it.copy(busy = false, closing = true)
                    is ResetResult.Failed -> it.copy(busy = false, failed = true)
                    ResetResult.AlreadyRunning -> it.copy(busy = false)
                }
            }
            if (result is ResetResult.Failed) readFolders()
        }
    }
}
