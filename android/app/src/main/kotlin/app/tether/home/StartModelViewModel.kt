package app.tether.home

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.core.generated.ProviderView
import app.tether.providers.ProviderGateway
import app.tether.session.ModelChoice
import app.tether.session.ModelGroup
import app.tether.session.ModelRef
import app.tether.session.ModelSheetState
import app.tether.session.SessionSettingsGateway
import app.tether.session.canRunAgents
import app.tether.session.sessionCall
import app.tether.session.sessionFailure
import app.tether.settings.DefaultModel
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * Feeds the model sheet on Home before a session exists. It lists the models of the providers with
 * a saved key. Choosing a model only sets the pick for the next session, through [onChosen]. It
 * does not change any saved default.
 */
class StartModelViewModel(
    private val settings: SessionSettingsGateway,
    private val providers: ProviderGateway,
    current: DefaultModel?,
    private val onChosen: (DefaultModel) -> Unit,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState =
        MutableStateFlow(
            ModelSheetState(current = current?.let { ModelRef(it.provider, it.modelId) }),
        )

    /** The screen state. It starts loading until the model lists are read. */
    val state: StateFlow<ModelSheetState> = mutableState.asStateFlow()

    init {
        viewModelScope.launch {
            sessionCall(io) { catalog() }
                .onSuccess { groups ->
                    mutableState.update { it.copy(loading = false, groups = groups) }
                }.onFailure { failure ->
                    mutableState.update {
                        it.copy(loading = false, failure = failure.sessionFailure())
                    }
                }
        }
    }

    /**
     * Picks [model] of [provider] for the next session. A model that cannot run agent sessions is
     * ignored.
     */
    fun choose(
        provider: ProviderView,
        model: ModelChoice,
    ) {
        if (!model.canRunAgents) return
        mutableState.update { it.copy(current = ModelRef(provider, model.id)) }
        onChosen(DefaultModel(provider, model.id))
    }

    /** Sets the search text that filters the model list. */
    fun onQueryChange(query: String) {
        mutableState.update { it.copy(query = query) }
    }

    private fun catalog(): List<ModelGroup> =
        ProviderView.entries
            .filter { providers.hasKey(it) }
            .map { ModelGroup(it, settings.models(it)) }
            .filter { it.models.isNotEmpty() }

    companion object {
        /** The view model for Home's start menu. [onChosen] receives each pick. */
        fun factory(
            settings: SessionSettingsGateway,
            providers: ProviderGateway,
            current: DefaultModel?,
            onChosen: (DefaultModel) -> Unit,
        ) = viewModelFactory {
            initializer { StartModelViewModel(settings, providers, current, onChosen) }
        }
    }
}
