package app.tether.settings.mcp

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** One environment row. Its value is never included in state text. */
data class StdioEnvironmentDraft(
    val name: String = "",
    val value: String = "",
    val revealed: Boolean = false,
) {
    override fun toString(): String =
        "StdioEnvironmentDraft(name=$name, value=<hidden>, revealed=$revealed)"
}

/** State of the stdio add form. Environment values are cleared after the core saves them. */
@Immutable
data class AddStdioMcpServerUiState(
    val name: String = "",
    val command: String = "",
    val arguments: String = "",
    val environment: List<StdioEnvironmentDraft> = emptyList(),
    val adding: Boolean = false,
    val problem: McpProblem? = null,
    val addedId: String? = null,
    val displayCommand: String? = null,
) {
    val nameValid: Boolean get() = isValidServerName(name)
    val commandValid: Boolean get() = isValidStdioCommand(command)
    val argumentsValid: Boolean get() = isValidStdioArguments(arguments)
    val environmentValid: Boolean
        get() =
            environment.all {
                isValidEnvironmentName(it.name) &&
                    isValidEnvironmentValue(it.value)
            }
    val canAdd: Boolean
        get() =
            nameValid &&
                commandValid &&
                argumentsValid &&
                environmentValid &&
                !adding &&
                addedId == null
    val canAddEnvironment: Boolean
        get() = environment.size < MCP_MAX_ENVIRONMENT_ENTRIES && addedId == null && !adding

    override fun toString(): String =
        "AddStdioMcpServerUiState(name=$name, command=$command, arguments=$arguments, " +
            "environment=${environment.size}, adding=$adding, problem=$problem, " +
            "addedId=$addedId, displayCommand=$displayCommand)"
}

/** Coordinates stdio server validation, secret submission, and the masked display command. */
class AddStdioMcpServerViewModel(
    private val gateway: McpGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(AddStdioMcpServerUiState())

    val state: StateFlow<AddStdioMcpServerUiState> = mutableState.asStateFlow()

    fun onNameChange(text: String) = edit { copy(name = text) }

    fun onCommandChange(text: String) = edit { copy(command = text) }

    fun onArgumentsChange(text: String) = edit { copy(arguments = text) }

    fun onEnvironmentNameChange(
        index: Int,
        text: String,
    ) = edit { copy(environment = environment.updateAt(index) { it.copy(name = text) }) }

    fun onEnvironmentValueChange(
        index: Int,
        text: String,
    ) = edit { copy(environment = environment.updateAt(index) { it.copy(value = text) }) }

    fun toggleReveal(index: Int) =
        edit {
            copy(environment = environment.updateAt(index) { it.copy(revealed = !it.revealed) })
        }

    fun addEnvironment() {
        if (state.value.canAddEnvironment) {
            edit {
                copy(
                    environment =
                        environment + StdioEnvironmentDraft(),
                )
            }
        }
    }

    fun removeEnvironment(index: Int) =
        edit { copy(environment = environment.filterIndexed { current, _ -> current != index }) }

    fun dismissProblem() = mutableState.update { it.copy(problem = null) }

    fun add() {
        val typed = state.value
        if (!typed.canAdd) return
        val entries = typed.environment.map { McpEnvironmentEntry(it.name, it.value) }
        mutableState.update { it.copy(adding = true, problem = null) }
        viewModelScope.launch {
            callCore(io) {
                gateway.addStdio(
                    typed.name,
                    typed.command,
                    stdioArguments(typed.arguments),
                    entries,
                )
            }.fold(
                onSuccess = { id -> onSaved(id) },
                onFailure = { failure ->
                    mutableState.update {
                        it.copy(adding = false, problem = failure.mcpProblem())
                    }
                },
            )
        }
    }

    private suspend fun onSaved(id: String) {
        val displayCommand =
            callCore(io) { gateway.servers().firstOrNull { it.id == id }?.displayCommand }
                .getOrNull()
        mutableState.update {
            it.copy(
                adding = false,
                addedId = id,
                environment = emptyList(),
                displayCommand = displayCommand,
            )
        }
    }

    private fun edit(change: AddStdioMcpServerUiState.() -> AddStdioMcpServerUiState) {
        mutableState.update { current ->
            if (current.adding ||
                current.addedId != null
            ) {
                current
            } else {
                current.change().copy(problem = null)
            }
        }
    }

    companion object {
        fun factory(gateway: McpGateway) =
            viewModelFactory { initializer { AddStdioMcpServerViewModel(gateway) } }
    }
}

private fun List<StdioEnvironmentDraft>.updateAt(
    index: Int,
    change: (StdioEnvironmentDraft) -> StdioEnvironmentDraft,
): List<StdioEnvironmentDraft> =
    mapIndexed { current, draft -> if (current == index) change(draft) else draft }
