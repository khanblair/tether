package app.tether.memory

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * What the Vault list shows. With a blank [query] it shows every note: the index first, the log
 * second, then the rest by path. With a query it shows the search hits in the core's order.
 */
@Immutable
data class VaultListUiState(
    val query: String = "",
    val notes: List<VaultNote> = emptyList(),
    val loading: Boolean = true,
    val problem: AreaProblem? = null,
)

/** State holder for the Vault list. Each read and search runs on [io]. */
class VaultListViewModel(
    private val gateway: VaultGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(VaultListUiState())

    /** The list state. */
    val state: StateFlow<VaultListUiState> = mutableState.asStateFlow()

    init {
        showAllNotes()
    }

    /** Searches the vault for [text]. A blank text shows every note again. */
    fun onQueryChange(text: String) {
        mutableState.value = mutableState.value.copy(query = text, problem = null)
        runCurrentQuery()
    }

    /** Runs the current query again, so notes created or edited since the last read show up. */
    fun refresh() {
        runCurrentQuery()
    }

    private fun runCurrentQuery() {
        val needle = mutableState.value.query.trim()
        if (needle.isEmpty()) {
            showAllNotes()
            return
        }
        viewModelScope.launch {
            val result = callCore(io) { gateway.search(needle, SEARCH_LIMIT) }
            if (mutableState.value.query.trim() == needle) publish(result)
        }
    }

    private fun showAllNotes() {
        viewModelScope.launch { publish(callCore(io) { sortVaultNotes(gateway.list()) }) }
    }

    /** Shows a finished read: a failure sets the problem, a success clears it. */
    private fun publish(result: Result<List<VaultNote>>) {
        val current = mutableState.value
        mutableState.value =
            result.fold(
                onSuccess = { current.copy(notes = it, loading = false, problem = null) },
                onFailure = {
                    current.copy(
                        notes = emptyList(),
                        loading = false,
                        problem = it.areaProblem(),
                    )
                },
            )
    }

    private companion object {
        const val SEARCH_LIMIT = 50
    }
}
