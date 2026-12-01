package app.tether.storage.projects

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.storage.DeleteProjectResult
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Lists the projects and deletes one on request. Gateway calls run on [io]. [onDeleted] gets the
 * project's name and the bytes it gave back, once the delete has succeeded.
 */
class ProjectsStorageViewModel(
    private val gateway: StorageGateway,
    private val onDeleted: (name: String, freedBytes: Long) -> Unit = { _, _ -> },
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ProjectsStorageState())

    /** The screen state. */
    val state: StateFlow<ProjectsStorageState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the project list again, largest first. */
    fun refresh() {
        viewModelScope.launch {
            projectCall(io) { gateway.sortedProjects() }
                .onSuccess { list ->
                    mutableState.update { it.copy(projects = list, loadFailed = false) }
                }.onFailure {
                    mutableState.update { it.copy(loadFailed = true) }
                }
        }
    }

    /** Opens the sheet for [project] at its actions step. */
    fun open(project: ProjectStorage) {
        mutableState.update {
            it.copy(selected = project, step = ProjectSheetStep.Actions, failure = null)
        }
    }

    /** Moves the open sheet to a confirmation step. */
    fun choose(step: ProjectSheetStep) {
        if (mutableState.value.busyProjectId != null) return
        mutableState.update { it.copy(step = step, failure = null) }
    }

    /** Closes the archive or restore sheet, then reloads the list: its files may have changed. */
    fun finishFlow() {
        mutableState.update {
            it.copy(selected = null, step = ProjectSheetStep.Actions, failure = null)
        }
        refresh()
    }

    /** Closes the sheet. A delete in progress keeps it open. */
    fun dismiss() {
        if (mutableState.value.busyProjectId != null) return
        mutableState.update {
            it.copy(selected = null, step = ProjectSheetStep.Actions, failure = null)
        }
    }

    /**
     * Runs the delete the confirmation step asks for. A second call while one runs does nothing.
     * Success closes the sheet, reloads the list, and reports through [onDeleted].
     */
    fun confirmDelete() {
        val current = mutableState.value
        val project = current.selected
        val files = filesFor(current.step)
        if (project == null || files == null || current.busyProjectId != null) return
        mutableState.update { it.copy(busyProjectId = project.projectId, failure = null) }
        viewModelScope.launch {
            projectCall(io) { gateway.deleteProject(project.projectId, files) }
                .onSuccess { result -> finishDelete(project, result) }
                .onFailure { error ->
                    mutableState.update {
                        it.copy(busyProjectId = null, failure = deleteFailureOf(error))
                    }
                }
        }
    }

    private fun finishDelete(
        project: ProjectStorage,
        result: DeleteProjectResult,
    ) {
        mutableState.update {
            it.copy(
                busyProjectId = null,
                selected = null,
                step = ProjectSheetStep.Actions,
                failure = null,
            )
        }
        onDeleted(project.name, result.totalFreed)
        refresh()
    }

    companion object {
        /** The view model for the projects screen, reading through [gateway]. */
        fun factory(
            gateway: StorageGateway,
            onDeleted: (name: String, freedBytes: Long) -> Unit,
        ) = viewModelFactory { initializer { ProjectsStorageViewModel(gateway, onDeleted) } }
    }
}

/** Runs one storage call on [io]. Cancellation passes through; every other failure is a result. */
@Suppress("TooGenericExceptionCaught")
private suspend fun <T> projectCall(
    io: CoroutineDispatcher,
    block: () -> T,
): Result<T> =
    try {
        Result.success(withContext(io) { block() })
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: Exception) {
        Result.failure(failure)
    }
