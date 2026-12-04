package app.tether.home

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.session.SessionGateway
import app.tether.session.SessionSettingsException
import app.tether.updates.UpdatesUiState
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/**
 * What the Sessions screen shows. [groups] follow [query] and [filter]. [update] is the newer app
 * version, when one is out, shown at the top of Needs you. [selected] holds the ids of the
 * selected rows; selection mode is on while it is not empty. [failed] is true after a pin or an
 * archive the core refused, until [SessionsViewModel.dismissFailure].
 */
@Immutable
data class SessionsUiState(
    val query: String = "",
    val searching: Boolean = false,
    val filter: SessionsFilter = SessionsFilter.All,
    val groups: SessionGroups = SessionGroups(emptyList(), emptyList(), emptyList()),
    val update: AttentionItem.Update? = null,
    val selected: Set<String> = emptySet(),
    val totalCount: Int = 0,
    val now: Long = 0L,
    val loading: Boolean = true,
    val failed: Boolean = false,
) {
    /** True while at least one row is selected. */
    val selecting: Boolean get() = selected.isNotEmpty()

    /** The rows a batch action would change, in list order. */
    val selectedSessions: List<SessionSummary>
        get() =
            (groups.needsYou + groups.running + groups.earlier).filter { it.id in selected }
}

/**
 * State holder for the Sessions screen. The source and the gateway call the core, which blocks, so
 * they run on [io]. A pin or an archive reads the list again and calls [onChanged] so the drawer
 * follows. [refresh] reads the list again when the screen resumes.
 */
class SessionsViewModel(
    private val source: SessionsSource,
    private val actions: SessionGateway,
    updates: StateFlow<UpdatesUiState>,
    private val clock: () -> Long,
    private val onChanged: () -> Unit = {},
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private data class Loaded(
        val active: List<SessionSummary>,
        val archived: List<SessionSummary>,
    )

    private val loaded = MutableStateFlow<Loaded?>(null)
    private var reading: Job? = null
    private val controls = MutableStateFlow(Controls())
    private val mutableState = MutableStateFlow(SessionsUiState())

    /** The screen state. */
    val state: StateFlow<SessionsUiState> = mutableState.asStateFlow()

    private data class Controls(
        val query: String = "",
        val searching: Boolean = false,
        val filter: SessionsFilter = SessionsFilter.All,
        val selected: Set<String> = emptySet(),
        val failed: Boolean = false,
    )

    init {
        viewModelScope.launch {
            combine(loaded, controls, updates) { list, control, update ->
                build(list, control, update)
            }.collect { mutableState.value = it }
        }
        refresh()
    }

    /**
     * Reads the sessions again. The list stays on screen while the read runs. A newer call cancels
     * the read before it, so an older read never overwrites a newer one.
     */
    fun refresh() {
        reading?.cancel()
        reading =
            viewModelScope.launch(io) {
                val next = Loaded(source.sessions(), source.archivedSessions())
                ensureActive()
                publish(next)
            }
    }

    private fun publish(next: Loaded) {
        loaded.value = next
        val known = (next.active + next.archived).map { it.id }.toSet()
        controls.value = controls.value.let { it.copy(selected = it.selected.intersect(known)) }
    }

    /** Filters the list by title or project name. The search does not open another screen. */
    fun onQueryChange(text: String) {
        controls.value = controls.value.copy(query = text)
    }

    /** Shows or hides the search field. Hiding it clears the query. */
    fun setSearching(searching: Boolean) {
        controls.value =
            controls.value.copy(
                searching = searching,
                query = if (searching) controls.value.query else "",
            )
    }

    /** Chooses the scope. A new scope clears the selection, because its rows are gone. */
    fun setFilter(filter: SessionsFilter) {
        controls.value = controls.value.copy(filter = filter, selected = emptySet())
    }

    /** Selects the row, or clears it when it was selected. The first one turns selection on. */
    fun toggleSelected(id: String) {
        val current = controls.value
        val next = if (id in current.selected) current.selected - id else current.selected + id
        controls.value = current.copy(selected = next)
    }

    /** Clears the selection, which ends selection mode. */
    fun clearSelection() {
        controls.value = controls.value.copy(selected = emptySet())
    }

    /** Pins or unpins one session. */
    fun pin(
        id: String,
        pinned: Boolean,
    ) = change { each(listOf(id)) { actions.pin(it, pinned) } }

    /** Archives one session, or restores it when [archived] is false. */
    fun archive(
        id: String,
        archived: Boolean,
    ) = change { each(listOf(id)) { actions.archive(it, archived) } }

    /** Pins or unpins every selected row that shows, then leaves selection mode. */
    fun pinSelected(pinned: Boolean) {
        val ids = mutableState.value.selected.toList()
        change { each(ids) { actions.pin(it, pinned) } }
        clearSelection()
    }

    /** Archives or restores every selected row that shows, then leaves selection mode. */
    fun archiveSelected(archived: Boolean) {
        val ids = mutableState.value.selected.toList()
        change { each(ids) { actions.archive(it, archived) } }
        clearSelection()
    }

    /** Hides the failure line. */
    fun dismissFailure() {
        controls.value = controls.value.copy(failed = false)
    }

    /** Runs [block] on [io]. It returns false when any row failed, which shows the failure line. */
    private fun change(block: () -> Boolean) {
        viewModelScope.launch(io) {
            if (!block()) controls.value = controls.value.copy(failed = true)
            refresh()
            onChanged()
        }
    }

    /** Applies [action] to every id, even after one fails. True when none failed. */
    private fun each(
        ids: List<String>,
        action: (String) -> Unit,
    ): Boolean {
        var allChanged = true
        ids.forEach { id ->
            try {
                action(id)
            } catch (_: SessionSettingsException) {
                allChanged = false
            }
        }
        return allChanged
    }

    private fun build(
        list: Loaded?,
        control: Controls,
        updates: UpdatesUiState,
    ): SessionsUiState {
        val all = list?.active.orEmpty()
        val shown = if (control.filter == SessionsFilter.Archived) list?.archived.orEmpty() else all
        val update =
            updates.newerVersion
                ?.takeIf { control.filter == SessionsFilter.All && control.query.isBlank() }
                ?.let { AttentionItem.Update(it, updates.currentVersion) }
        val groups = sessionGroups(shown, control.query, control.filter)
        val visible = (groups.needsYou + groups.running + groups.earlier).map { it.id }.toSet()
        return SessionsUiState(
            query = control.query,
            searching = control.searching,
            filter = control.filter,
            groups = groups,
            update = update,
            selected = control.selected.intersect(visible),
            totalCount = shown.size,
            now = clock(),
            loading = list == null,
            failed = control.failed,
        )
    }

    companion object {
        /** Builds the screen model. [clock] gives the time in milliseconds. */
        fun factory(
            source: SessionsSource,
            actions: SessionGateway,
            updates: StateFlow<UpdatesUiState>,
            onChanged: () -> Unit,
            clock: () -> Long = { System.currentTimeMillis() },
        ) = viewModelFactory {
            initializer { SessionsViewModel(source, actions, updates, clock, onChanged) }
        }
    }
}
