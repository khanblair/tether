package app.tether.session.context

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.providers.callCore
import app.tether.session.compose.CommandsGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * What the Help screen shows. [loading] stays true until the first read finishes. [groups] holds
 * every built-in command and installed skill, grouped. [failed] is true after a read that did not
 * succeed.
 */
@Immutable
data class HelpUiState(
    val loading: Boolean = true,
    val failed: Boolean = false,
    val groups: List<HelpCommandGroup> = emptyList(),
)

/**
 * State holder for the Help screen. The command list comes from [CommandsGateway], which blocks,
 * so it is read on [io]. [retry] reads it again after a failure.
 */
class HelpViewModel(
    private val gateway: CommandsGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(HelpUiState())

    /** The screen state. */
    val state: StateFlow<HelpUiState> = mutableState.asStateFlow()

    init {
        load()
    }

    /** Reads the command list again after a failure. */
    fun retry() {
        mutableState.update { it.copy(loading = true, failed = false) }
        load()
    }

    private fun load() {
        viewModelScope.launch {
            callCore(io) { gateway.commands() }
                .onSuccess { commands ->
                    mutableState.value =
                        HelpUiState(loading = false, groups = groupHelpCommands(commands))
                }.onFailure {
                    mutableState.value = HelpUiState(loading = false, failed = true)
                }
        }
    }

    companion object {
        /** Builds the Help model from [gateway]. */
        fun factory(gateway: CommandsGateway) =
            viewModelFactory {
                initializer { HelpViewModel(gateway) }
            }
    }
}
