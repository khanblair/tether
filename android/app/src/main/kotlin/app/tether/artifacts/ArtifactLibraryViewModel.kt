package app.tether.artifacts

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class ArtifactLibraryTab { Yours, Templates }

enum class ArtifactSort { Recent, Title }

/**
 * The library filter. [Format] shows the agent-made artifacts of one format. [Editor] shows the
 * old artifacts, the five editor kinds.
 */
sealed interface LibraryFilter {
    /** Every artifact. */
    data object All : LibraryFilter

    /** The agent-made artifacts in [format]. */
    data class Format(
        val format: ArtifactFormat,
    ) : LibraryFilter

    /** The artifacts that open in an editor. */
    data object Editor : LibraryFilter
}

data class ArtifactLibraryState(
    val tab: ArtifactLibraryTab = ArtifactLibraryTab.Yours,
    val query: String = "",
    val filter: LibraryFilter = LibraryFilter.All,
    val sort: ArtifactSort = ArtifactSort.Recent,
    val artifacts: List<ArtifactSummary> = emptyList(),
    val templates: List<ArtifactTemplate> = emptyList(),
    val loading: Boolean = true,
    val failed: Boolean = false,
    val actionFailed: Boolean = false,
    val busy: Boolean = false,
)

/** Orders the library list. The gateway already filtered by query and kind. */
internal fun sortArtifacts(
    items: List<ArtifactSummary>,
    sort: ArtifactSort,
): List<ArtifactSummary> =
    when (sort) {
        ArtifactSort.Recent -> items.sortedByDescending { it.updatedAtSeconds }
        ArtifactSort.Title ->
            items.sortedWith(
                compareBy(
                    String.CASE_INSENSITIVE_ORDER,
                ) {
                    it.title
                },
            )
    }

/** Narrows the template gallery by kind, then by a case-insensitive title or description match. */
internal fun filterTemplates(
    templates: List<ArtifactTemplate>,
    query: String,
    kind: ArtifactKind?,
): List<ArtifactTemplate> =
    templates.filter { template ->
        (kind == null || template.kind == kind) &&
            (
                query.isBlank() ||
                    template.title.contains(query.trim(), ignoreCase = true) ||
                    template.description.contains(query.trim(), ignoreCase = true)
            )
    }

/** Library state stays independent of Compose and owns each durable action. */
class ArtifactLibraryViewModel(
    private val gateway: ArtifactGateway,
) : ViewModel() {
    private val mutable = MutableStateFlow(ArtifactLibraryState())
    val state = mutable.asStateFlow()
    private var loadJob: Job? = null

    init {
        refresh()
        viewModelScope.launch {
            runCatching { gateway.templates() }
                .onSuccess { templates -> mutable.update { it.copy(templates = templates) } }
                .onFailure { mutable.update { it.copy(actionFailed = true) } }
        }
    }

    fun setTab(tab: ArtifactLibraryTab) = mutable.update { it.copy(tab = tab) }

    fun setQuery(query: String) {
        mutable.update { it.copy(query = query) }
        refresh()
    }

    fun setFilter(filter: LibraryFilter) {
        mutable.update { it.copy(filter = filter) }
        refresh()
    }

    fun setSort(sort: ArtifactSort) = mutable.update { it.copy(sort = sort) }

    fun dismissError() = mutable.update { it.copy(actionFailed = false) }

    fun refresh() {
        loadJob?.cancel()
        val query =
            mutable.value.query
                .trim()
                .takeIf(String::isNotEmpty)
        val filter = mutable.value.filter
        loadJob =
            viewModelScope.launch {
                mutable.update { it.copy(loading = true, failed = false) }
                runCatching { listFor(filter, query) }
                    .onSuccess { list ->
                        mutable.update { it.copy(artifacts = list, loading = false) }
                    }.onFailure { mutable.update { it.copy(loading = false, failed = true) } }
            }
    }

    /** Lists the rows for [filter]. Format rows come from the Text kind. */
    private suspend fun listFor(
        filter: LibraryFilter,
        query: String?,
    ): List<ArtifactSummary> =
        when (filter) {
            LibraryFilter.All -> gateway.list(query, null)
            is LibraryFilter.Format ->
                gateway
                    .list(query, ArtifactKind.Text)
                    .filter { it.format == filter.format }
            LibraryFilter.Editor ->
                gateway
                    .list(query, null)
                    .filter { it.kind != ArtifactKind.Text }
        }

    fun createBlank(
        kind: ArtifactKind,
        title: String,
        content: ArtifactContent,
        onCreated: (String) -> Unit,
    ) = mutate(onCreated) {
        gateway.create(kind, title, content.toJson())
    }

    fun createFromTemplate(
        templateId: String,
        onCreated: (String) -> Unit,
    ) = mutate(onCreated) {
        gateway.createFromTemplate(templateId)
    }

    fun duplicate(
        id: String,
        onCreated: (String) -> Unit,
    ) = mutate(onCreated) {
        gateway.duplicate(id)
    }

    fun rename(
        id: String,
        title: String,
    ) {
        if (title.isBlank()) return
        mutate(onCreated = {}) {
            val record = gateway.get(id)
            gateway.save(id, record.revision, title.trim(), record.payloadJson)
        }
    }

    fun delete(id: String) {
        viewModelScope.launch {
            mutable.update { it.copy(busy = true, actionFailed = false) }
            runCatching { gateway.delete(id) }
                .onFailure { mutable.update { it.copy(actionFailed = true) } }
            mutable.update { it.copy(busy = false) }
            refresh()
        }
    }

    private fun mutate(
        onCreated: (String) -> Unit,
        block: suspend () -> ArtifactRecord,
    ) {
        viewModelScope.launch {
            mutable.update { it.copy(busy = true, actionFailed = false) }
            runCatching { block() }
                .onSuccess { onCreated(it.id) }
                .onFailure { mutable.update { it.copy(actionFailed = true) } }
            mutable.update { it.copy(busy = false) }
            refresh()
        }
    }
}
