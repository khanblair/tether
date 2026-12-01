package app.tether.storage.archive

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.projectarchive.ArchiveFiles
import app.tether.projectarchive.ArchiveUri
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The steps of Restore from file. */
sealed interface RestoreStep {
    /** The file picker is open. */
    data object Waiting : RestoreStep

    /** The zip is copied in and the files are put back. */
    data object Restoring : RestoreStep

    /** The project files are back on the phone. */
    data object Restored : RestoreStep

    /** The restore stopped. The project keeps its state. */
    data class Failed(
        val problem: RestoreProblem,
    ) : RestoreStep
}

/** What the Restore from file sheet shows. */
@Immutable
data class RestoreUiState(
    val projectName: String = "",
    val step: RestoreStep = RestoreStep.Waiting,
)

/**
 * Restore from file: copies the picked zip into a temp file, asks the core to put the project
 * files back, and deletes the temp file in every outcome.
 */
class RestoreArchiveViewModel(
    private val projectId: String,
    projectName: String,
    private val storage: StorageGateway,
    private val files: ArchiveFiles,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(RestoreUiState(projectName = projectName))

    /** The screen state. */
    val state: StateFlow<RestoreUiState> = mutableState.asStateFlow()

    /** The person picked [uri]. Starts the restore. Ignored after the first pick. */
    fun onPicked(uri: ArchiveUri) {
        if (mutableState.value.step != RestoreStep.Waiting) return
        mutableState.update { it.copy(step = RestoreStep.Restoring) }
        viewModelScope.launch(io) {
            val next = restoreFrom(uri)
            mutableState.update { it.copy(step = next) }
        }
    }

    private fun restoreFrom(uri: ArchiveUri): RestoreStep {
        val copy =
            runCatching { files.copyIn(uri) }
                .getOrElse { return RestoreStep.Failed(RestoreProblem.Other) }
        val result = runCatching { storage.restoreProjectArchive(projectId, copy.path) }
        files.delete(copy)
        return result.fold(
            onSuccess = { RestoreStep.Restored },
            onFailure = { RestoreStep.Failed(restoreProblemOf(it)) },
        )
    }
}
