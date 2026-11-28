package app.tether.readiness

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The data area shown by the readiness screen. */
sealed interface ReadinessContent {
    /** The first report has not returned. */
    data object Loading : ReadinessContent

    /** No project is selected. */
    data object NoProject : ReadinessContent

    /** A report was read successfully. */
    data class Loaded(
        val report: ReadinessReport,
    ) : ReadinessContent

    /** The report could not be read. */
    data class Failed(
        val failure: ReadinessFailure,
    ) : ReadinessContent
}

/** Everything the readiness screen renders. */
data class ReadinessUiState(
    val projectId: String? = null,
    val content: ReadinessContent = ReadinessContent.Loading,
    val refreshing: Boolean = false,
)

/** The summary line's state, kept separate from string resources for direct testing. */
sealed interface ReadinessSummary {
    /** There are no actionable issues. */
    data object Ready : ReadinessSummary

    /** There are [count] actionable issues. */
    data class NeedsFixes(
        val count: Int,
    ) : ReadinessSummary
}

/** Chooses the summary state for [issueCount]. */
fun readinessSummary(issueCount: Int): ReadinessSummary =
    if (issueCount <= 0) ReadinessSummary.Ready else ReadinessSummary.NeedsFixes(issueCount)

/** Loads a project readiness report and keeps project selection in screen state. */
class ReadinessViewModel(
    private val gateway: ReadinessGateway,
    projectId: String? = null,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState =
        MutableStateFlow(
            ReadinessUiState(
                projectId = projectId,
                content =
                    if (projectId == null) {
                        ReadinessContent.NoProject
                    } else {
                        ReadinessContent.Loading
                    },
            ),
        )
    private var loadJob: Job? = null

    /** The selected project, report, and refresh state. */
    val state: StateFlow<ReadinessUiState> = mutableState.asStateFlow()

    init {
        if (projectId != null) refresh()
    }

    /** Changes the project and reads its report again. */
    fun selectProject(projectId: String?) {
        if (state.value.projectId == projectId) return
        loadJob?.cancel()
        mutableState.value =
            ReadinessUiState(
                projectId = projectId,
                content =
                    if (projectId == null) {
                        ReadinessContent.NoProject
                    } else {
                        ReadinessContent.Loading
                    },
            )
        if (projectId != null) refresh()
    }

    /** Reads the selected project's report again. */
    fun refresh() {
        val project = state.value.projectId
        if (project == null) {
            mutableState.update {
                it.copy(content = ReadinessContent.NoProject, refreshing = false)
            }
            return
        }
        loadJob?.cancel()
        mutableState.update { current ->
            current.copy(
                content =
                    if (current.content is ReadinessContent.Loaded) {
                        current.content
                    } else {
                        ReadinessContent.Loading
                    },
                refreshing = true,
            )
        }
        loadJob =
            viewModelScope.launch {
                callCore(io) { gateway.report(project) }
                    .onSuccess { report ->
                        mutableState.value =
                            ReadinessUiState(
                                projectId = project,
                                content = ReadinessContent.Loaded(report),
                            )
                    }.onFailure { error ->
                        mutableState.value =
                            ReadinessUiState(
                                projectId = project,
                                content = ReadinessContent.Failed(error.toReadinessFailure()),
                            )
                    }
            }
    }

    companion object {
        /** Builds a readiness model for one selected project. */
        fun factory(
            gateway: ReadinessGateway,
            projectId: String? = null,
            io: CoroutineDispatcher = Dispatchers.IO,
        ) = viewModelFactory {
            initializer { ReadinessViewModel(gateway, projectId, io) }
        }
    }
}

private fun Throwable.toReadinessFailure(): ReadinessFailure =
    (this as? ReadinessCallFailed)?.failure ?: ReadinessFailure.Unknown
