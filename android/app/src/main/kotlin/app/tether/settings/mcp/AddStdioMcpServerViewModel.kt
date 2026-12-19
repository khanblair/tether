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

/**
 * State of the stdio add or edit form. Environment values are cleared after the core saves them.
 * [editingId] is set when the form edits a saved server. A saved variable may stay empty.
 */
@Immutable
data class AddStdioMcpServerUiState(
    val editingId: String? = null,
    val name: String = "",
    val command: String = "",
    val arguments: String = "",
    val environment: List<StdioEnvironmentDraft> = emptyList(),
    val savedEnvironmentNames: List<String> = emptyList(),
    val savedArguments: List<String> = emptyList(),
    val savedArgumentsText: String = "",
    val adding: Boolean = false,
    val problem: McpProblem? = null,
    val addedId: String? = null,
    val displayCommand: String? = null,
) {
    val editing: Boolean get() = editingId != null
    val nameValid: Boolean get() = isValidServerName(name)
    val commandValid: Boolean get() = isValidStdioCommand(command)
    val argumentsValid: Boolean get() = isValidStdioArguments(arguments)
    val environmentValid: Boolean
        get() =
            environment.all {
                isValidEnvironmentName(it.name) &&
                    it.valueAllowed(editing, savedEnvironmentNames)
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
    editing: McpServer? = null,
) : ViewModel() {
    private val mutableState = MutableStateFlow(initialStdioState(editing))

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
        mutableState.update { it.copy(adding = true, problem = null) }
        viewModelScope.launch {
            callCore(io) { save(typed) }.fold(
                onSuccess = { id -> onSaved(id) },
                onFailure = { failure ->
                    mutableState.update {
                        it.copy(adding = false, problem = failure.mcpProblem())
                    }
                },
            )
        }
    }

    /** Adds the server, or sends the changes to the one being edited. Returns its id. */
    private fun save(typed: AddStdioMcpServerUiState): String {
        val arguments = argumentsToSave(typed)
        val editingId = typed.editingId
        if (editingId == null) {
            return gateway.addStdio(
                typed.name,
                typed.command,
                arguments,
                typed.environment.map { McpEnvironmentEntry(it.name, it.value) },
            )
        }
        gateway.update(
            McpServerUpdate(
                id = editingId,
                name = typed.name,
                url = null,
                command = typed.command,
                args = arguments,
                headers = emptyList(),
                env =
                    typed.environment.map {
                        McpSecretUpdate(it.name, if (it.value.isEmpty()) null else it.value)
                    },
                urlSecrets = emptyList(),
            ),
        )
        return editingId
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

        /** Builds the edit form for [server], prefilled from the saved names. */
        fun factory(
            gateway: McpGateway,
            server: McpServer,
        ) = viewModelFactory {
            initializer { AddStdioMcpServerViewModel(gateway, editing = server) }
        }
    }
}

/**
 * The argument list to send. The text box cannot show an empty argument or one with a line break,
 * so an edit that left the text alone sends the saved list as it was.
 */
private fun argumentsToSave(typed: AddStdioMcpServerUiState): List<String> =
    if (typed.editing && typed.arguments == typed.savedArgumentsText) {
        typed.savedArguments
    } else {
        stdioArguments(typed.arguments)
    }

/**
 * An empty value is allowed when the form adds a server. In edit mode it is allowed only for a
 * saved name, which then keeps its saved value.
 */
private fun StdioEnvironmentDraft.valueAllowed(
    editing: Boolean,
    savedNames: List<String>,
): Boolean = if (value.isEmpty()) !editing || name in savedNames else isValidEnvironmentValue(value)

/** The form for [server], prefilled with its saved command, arguments, and variable names. */
private fun initialStdioState(server: McpServer?): AddStdioMcpServerUiState {
    if (server == null) return AddStdioMcpServerUiState()
    return AddStdioMcpServerUiState(
        editingId = server.id,
        name = server.name,
        command = server.command.orEmpty(),
        arguments = server.args.joinToString("\n"),
        savedArguments = server.args,
        savedArgumentsText = server.args.joinToString("\n"),
        environment = server.envNames.map { StdioEnvironmentDraft(name = it) },
        savedEnvironmentNames = server.envNames,
    )
}

private fun List<StdioEnvironmentDraft>.updateAt(
    index: Int,
    change: (StdioEnvironmentDraft) -> StdioEnvironmentDraft,
): List<StdioEnvironmentDraft> =
    mapIndexed { current, draft -> if (current == index) change(draft) else draft }
