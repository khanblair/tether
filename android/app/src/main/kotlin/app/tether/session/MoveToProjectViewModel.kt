package app.tether.session

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.home.ProjectSummary
import app.tether.home.ProjectsSource
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * The move sheet's state. [projects] is null until the list has loaded, and then the most
 * recently active project comes first. [moving] is true while the core moves the chat.
 */
data class MoveToProjectState(
    val projects: List<ProjectSummary>? = null,
    val moving: Boolean = false,
    val failure: SessionFailure? = null,
)

/**
 * Lists the projects for the move sheet, and moves the chat into the project picked. [onMoved]
 * runs with the project's name after the core has moved the chat. A pick while a move runs, or
 * before the list has loaded, does nothing.
 */
class MoveToProjectViewModel(
    private val deps: SessionSheetDeps,
    private val source: ProjectsSource?,
    private val onMoved: (projectName: String) -> Unit,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(MoveToProjectState())

    /** The screen state. */
    val state: StateFlow<MoveToProjectState> = mutableState.asStateFlow()

    init {
        viewModelScope.launch {
            val projects =
                sessionCall(io) { source?.projects().orEmpty() }
                    .getOrElse { emptyList() }
            mutableState.update {
                it.copy(projects = projects.sortedByDescending(ProjectSummary::lastActivityAt))
            }
        }
    }

    /** Moves the chat into the project [projectId]. The sheet is closed by [onMoved]. */
    fun move(projectId: String) {
        val current = mutableState.value
        if (current.moving) return
        val project = current.projects?.firstOrNull { it.id == projectId } ?: return
        mutableState.update { it.copy(moving = true, failure = null) }
        viewModelScope.launch {
            sessionCall(io) { deps.settings.moveToProject(deps.sessionId, projectId) }
                .onSuccess { onMoved(project.name) }
                .onFailure { failure ->
                    mutableState.update {
                        it.copy(moving = false, failure = failure.sessionFailure())
                    }
                }
        }
    }

    companion object {
        /** The move sheet's view model, for the chat described by [deps]. */
        fun factory(
            deps: SessionSheetDeps,
            source: ProjectsSource?,
            onMoved: (projectName: String) -> Unit,
        ) = viewModelFactory { initializer { MoveToProjectViewModel(deps, source, onMoved) } }
    }
}

/** The banner text for a refused move: busy, an archived project, or any other failure. */
fun moveFailureTextRes(failure: SessionFailure): Int =
    when (failure) {
        SessionFailure.BUSY -> R.string.session_move_busy
        SessionFailure.PROJECT_ARCHIVED -> R.string.session_move_archived_project
        else -> R.string.session_move_failed
    }
