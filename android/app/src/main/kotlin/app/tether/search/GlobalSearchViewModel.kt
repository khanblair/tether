package app.tether.search

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout

private const val DEBOUNCE_MS = 300L
private const val SOURCE_TIMEOUT_MS = 4_000L

/** What one source has answered, or null in the map while it is still searching. */
private sealed interface Outcome {
    data class Found(
        val results: List<SearchResult>,
    ) : Outcome

    data object Failed : Outcome
}

/**
 * Searches every [SearchSource] at once. Typing waits 300 ms. Each source has 4 seconds, and a
 * source that fails or runs out of time marks only its own group as failed, so the others still
 * show. A group appears as soon as its sources answer. With [projectId] set and the scope on this
 * project, only the project-scoped groups run. A blank query never reaches a source.
 */
class GlobalSearchViewModel(
    private val sources: List<SearchSource>,
    private val recents: RecentSearches,
    private val projectId: String?,
    initialQuery: String,
) : ViewModel() {
    private val mutable =
        MutableStateFlow(
            GlobalSearchState(
                query = initialQuery,
                scope =
                    if (projectId ==
                        null
                    ) {
                        SearchScope.ALL_PROJECTS
                    } else {
                        SearchScope.THIS_PROJECT
                    },
                recents = recents.items.value,
            ),
        )
    private var pending: Job? = null

    /** The screen state. */
    val state: StateFlow<GlobalSearchState> = mutable.asStateFlow()

    init {
        viewModelScope.launch {
            recents.items.collect { list ->
                mutable.update { it.copy(recents = list) }
            }
        }
        if (initialQuery.isNotBlank()) runNow()
    }

    /** The person typed. The search starts after the debounce. A blank query clears the results. */
    fun onQueryChange(text: String) {
        mutable.update { it.copy(query = text) }
        pending?.cancel()
        if (text.isBlank()) {
            mutable.update { it.copy(groups = emptyMap(), searched = false) }
            return
        }
        pending =
            viewModelScope.launch {
                delay(DEBOUNCE_MS)
                search()
            }
    }

    /** The person picked a scope. It only applies when a project is in view. */
    fun setScope(scope: SearchScope) {
        if (projectId == null) return
        mutable.update { it.copy(scope = scope, filter = null) }
        if (mutable.value.query.isNotBlank()) runNow()
    }

    /** The person picked a chip, or null for All. */
    fun setFilter(group: SearchGroup?) = mutable.update { it.copy(filter = group) }

    /** The person pressed search on the keyboard. It saves the words and searches at once. */
    fun submit() {
        val query = mutable.value.query
        if (query.isBlank()) return
        recents.add(query)
        runNow()
    }

    /** A result was opened. It saves the words that found it. */
    fun resultOpened() {
        val query = mutable.value.query
        if (query.isNotBlank()) recents.add(query)
    }

    /** The person tapped a recent search. */
    fun useRecent(query: String) {
        mutable.update { it.copy(query = query, filter = null) }
        recents.add(query)
        runNow()
    }

    /** Removes one recent search. */
    fun removeRecent(query: String) = recents.remove(query)

    /** Removes every recent search. */
    fun clearRecents() = recents.clear()

    private fun runNow() {
        pending?.cancel()
        pending = viewModelScope.launch { search() }
    }

    private suspend fun search() {
        val current = mutable.value
        val request =
            SearchRequest(
                query = current.query.trim(),
                projectId = projectId.takeIf { current.scope == SearchScope.THIS_PROJECT },
            )
        val active =
            sources.filter {
                current.scope == SearchScope.ALL_PROJECTS ||
                    it.group.projectScoped
            }
        val answers = mutableMapOf<Int, Outcome>()
        publish(active, answers, done = false)
        coroutineScope {
            active.forEachIndexed { index, source ->
                launch {
                    answers[index] = ask(source, request)
                    publish(active, answers, done = false)
                }
            }
        }
        publish(active, answers, done = true)
    }

    @Suppress("TooGenericExceptionCaught")
    private suspend fun ask(
        source: SearchSource,
        request: SearchRequest,
    ): Outcome =
        try {
            withTimeout(SOURCE_TIMEOUT_MS) { Outcome.Found(source.search(request)) }
        } catch (_: TimeoutCancellationException) {
            Outcome.Failed
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            Outcome.Failed
        }

    private fun publish(
        active: List<SearchSource>,
        answers: Map<Int, Outcome>,
        done: Boolean,
    ) {
        val groups =
            active
                .withIndex()
                .groupBy({ it.value.group }, { it.index })
                .mapValues { (_, indexes) ->
                    val found =
                        indexes
                            .mapNotNull { (answers[it] as? Outcome.Found)?.results }
                            .flatten()
                    GroupState(
                        results = found.distinctBy { it.key },
                        loading = indexes.any { it !in answers },
                        failed = indexes.any { answers[it] is Outcome.Failed },
                    )
                }
        mutable.update { it.copy(groups = groups, searched = done) }
    }

    companion object {
        /** The view model. [projectId] is null when no project is in view. */
        fun factory(
            sources: List<SearchSource>,
            recents: RecentSearches,
            projectId: String?,
            initialQuery: String,
        ) = viewModelFactory {
            initializer { GlobalSearchViewModel(sources, recents, projectId, initialQuery) }
        }
    }
}
