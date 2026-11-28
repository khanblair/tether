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
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** What the approval switches show. [problem] is set when a change could not be saved. */
@Immutable
data class KnowledgeSettingsUiState(
    val loading: Boolean = true,
    val settings: KnowledgeSettings =
        KnowledgeSettings(skills = false, memory = false, vault = false),
    val problem: AreaProblem? = null,
)

/**
 * State holder for the approval switches. A switch moves at once; when the core refuses the
 * change, the switch goes back to its old value and [KnowledgeSettingsUiState.problem] is set.
 */
class KnowledgeSettingsViewModel(
    private val gateway: KnowledgeSettingsGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(KnowledgeSettingsUiState())

    /** The screen state. */
    val state: StateFlow<KnowledgeSettingsUiState> = mutableState.asStateFlow()

    init {
        viewModelScope.launch {
            val result = callCore(io) { gateway.get() }
            mutableState.update { state ->
                result.fold(
                    onSuccess = { state.copy(loading = false, settings = it, problem = null) },
                    onFailure = { state.copy(loading = false, problem = it.areaProblem()) },
                )
            }
        }
    }

    /** Sets the switch for [kind] to [enabled] and saves it. */
    fun toggle(
        kind: KnowledgeKind,
        enabled: Boolean,
    ) {
        mutableState.update {
            it.copy(settings = it.settings.with(kind, enabled), problem = null)
        }
        viewModelScope.launch {
            val result = callCore(io) { gateway.set(kind, enabled) }
            result.onFailure { failure ->
                mutableState.update {
                    it.copy(
                        settings = it.settings.with(kind, !enabled),
                        problem = failure.areaProblem(),
                    )
                }
            }
        }
    }
}
