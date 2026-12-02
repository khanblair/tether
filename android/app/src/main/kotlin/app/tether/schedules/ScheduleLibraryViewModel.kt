package app.tether.schedules

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

enum class ScheduleListTab { Yours, Templates }

enum class ScheduleListFilter { All, Enabled, NeedsAttention, Disabled }

enum class ScheduleListSort { NextRun, Recent, Title }

enum class ScheduleFailure { Load, Action, Template }

data class ScheduleLibraryState(
    val loading: Boolean = true,
    val busyId: String? = null,
    val tasks: List<ScheduleTask> = emptyList(),
    val templates: List<ScheduleTemplate> = emptyList(),
    val tab: ScheduleListTab = ScheduleListTab.Yours,
    val filter: ScheduleListFilter = ScheduleListFilter.All,
    val sort: ScheduleListSort = ScheduleListSort.NextRun,
    val query: String = "",
    val failure: ScheduleFailure? = null,
    val missingRequirement: ScheduleRequirement? = null,
)

/** The list keeps filter and search state across refreshes and task edits. */
class ScheduleLibraryViewModel(
    private val gateway: ScheduleGateway,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ScheduleLibraryState())
    val state: StateFlow<ScheduleLibraryState> = mutableState

    init {
        refresh()
    }

    fun setTab(tab: ScheduleListTab) = mutate { it.copy(tab = tab) }

    fun setFilter(filter: ScheduleListFilter) = mutate { it.copy(filter = filter) }

    fun setSort(sort: ScheduleListSort) = mutate { it.copy(sort = sort) }

    fun setQuery(query: String) = mutate { it.copy(query = query) }

    fun clearFailure() = mutate { it.copy(failure = null, missingRequirement = null) }

    fun refresh() {
        viewModelScope.launch {
            mutate { it.copy(loading = true, failure = null, missingRequirement = null) }
            try {
                val tasks = gateway.list()
                val templates = gateway.templates()
                mutate { it.copy(loading = false, tasks = tasks, templates = templates) }
            } catch (_: Exception) {
                mutate { it.copy(loading = false, failure = ScheduleFailure.Load) }
            }
        }
    }

    fun setEnabled(
        id: String,
        enabled: Boolean,
    ) = act(id) { gateway.setEnabled(id, enabled) }

    fun createFromTemplate(
        id: String,
        onCreated: (String) -> Unit,
    ) {
        viewModelScope.launch {
            mutate { it.copy(busyId = id, failure = null, missingRequirement = null) }
            try {
                val task = gateway.createFromTemplate(id)
                mutate {
                    it.copy(
                        busyId = null,
                        tasks = listOf(task) + it.tasks,
                        tab = ScheduleListTab.Yours,
                    )
                }
                onCreated(task.id)
            } catch (_: Exception) {
                mutate { it.copy(busyId = null, failure = ScheduleFailure.Template) }
            }
        }
    }

    private fun act(
        id: String,
        action: suspend () -> ScheduleTask,
    ) {
        viewModelScope.launch {
            mutate { it.copy(busyId = id, failure = null, missingRequirement = null) }
            try {
                val updated = action()
                mutate { state ->
                    state.copy(
                        busyId = null,
                        tasks = state.tasks.map { if (it.id == id) updated else it },
                    )
                }
            } catch (error: MissingScheduleRequirement) {
                mutate {
                    it.copy(
                        busyId = null,
                        failure = ScheduleFailure.Action,
                        missingRequirement = error.requirement,
                    )
                }
            } catch (_: Exception) {
                mutate { it.copy(busyId = null, failure = ScheduleFailure.Action) }
            }
        }
    }

    private inline fun mutate(change: (ScheduleLibraryState) -> ScheduleLibraryState) {
        mutableState.value = change(mutableState.value)
    }
}

/** Search, filter, and sort use the same saved tasks without changing the Rust data. */
internal fun visibleTasks(state: ScheduleLibraryState): List<ScheduleTask> {
    val query = state.query.trim()
    val rows =
        state.tasks.filter { task ->
            val matchesQuery =
                query.isBlank() ||
                    task.draft.title.contains(query, ignoreCase = true) ||
                    task.draft.prompt.contains(query, ignoreCase = true)
            val matchesFilter =
                when (state.filter) {
                    ScheduleListFilter.All -> true
                    ScheduleListFilter.Enabled -> task.enabled
                    ScheduleListFilter.Disabled -> !task.enabled
                    ScheduleListFilter.NeedsAttention ->
                        task.lastStatus in
                            setOf(
                                ScheduleRunStatus.WaitingApproval,
                                ScheduleRunStatus.Blocked,
                                ScheduleRunStatus.Delayed,
                                ScheduleRunStatus.Failed,
                                ScheduleRunStatus.Missed,
                            )
                }
            matchesQuery && matchesFilter
        }
    return when (state.sort) {
        ScheduleListSort.NextRun -> rows.sortedBy { it.nextRunAtMillis ?: Long.MAX_VALUE }
        ScheduleListSort.Recent ->
            rows.sortedByDescending { it.lastRunAtMillis ?: 0L }
        ScheduleListSort.Title ->
            rows.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.draft.title })
    }
}
