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

/**
 * One header row in the add form. [value] is a secret, so [toString] leaves it out. [revealed]
 * only changes what the field shows.
 */
data class HeaderDraft(
    val name: String = "",
    val value: String = "",
    val revealed: Boolean = false,
) {
    override fun toString(): String = "HeaderDraft(name=$name, value=<hidden>, revealed=$revealed)"
}

/** One `${NAME}` placeholder field under the address. [toString] leaves the value out. */
data class UrlSecretDraft(
    val name: String = "",
    val value: String = "",
    val revealed: Boolean = false,
) {
    override fun toString(): String =
        "UrlSecretDraft(name=$name, value=<hidden>, revealed=$revealed)"
}

/**
 * State of the add or edit form. The rule getters say what the form allows. [editingId] is set
 * when the form edits a saved server. [addedId] is set once the server is saved, and then the
 * form is read-only and shows [testResult].
 */
@Immutable
data class AddMcpServerUiState(
    val editingId: String? = null,
    val name: String = "",
    val url: String = "",
    val headers: List<HeaderDraft> = emptyList(),
    val urlSecrets: List<UrlSecretDraft> = emptyList(),
    val savedHeaderNames: List<String> = emptyList(),
    val savedUrlSecretNames: List<String> = emptyList(),
    val adding: Boolean = false,
    val problem: McpProblem? = null,
    val addedId: String? = null,
    val testing: Boolean = false,
    val testResult: McpTestResult? = null,
) {
    /** True when the form edits a saved server instead of adding one. */
    val editing: Boolean get() = editingId != null

    /** The name follows the core's rule. */
    val nameValid: Boolean get() = isValidServerName(name)

    /** The address starts with https://, holds no user name, and its placeholders are valid. */
    val urlValid: Boolean get() = isValidServerUrl(url)

    /**
     * Every header row has a valid name. A value is required, unless the row keeps a saved
     * header of the same name.
     */
    val headersValid: Boolean
        get() =
            headers.all {
                isValidHeaderName(it.name) &&
                    secretAllowed(it.value, savedHeaderNames.containsName(it.name))
            }

    /** Every placeholder field has a value, unless it keeps a saved value of the same name. */
    val urlSecretsValid: Boolean
        get() = urlSecrets.all { secretAllowed(it.value, it.name in savedUrlSecretNames) }

    /** Add or save is possible only for a valid form that is not saved or saving yet. */
    val canAdd: Boolean
        get() =
            nameValid && urlValid && headersValid && urlSecretsValid && !adding && addedId == null

    /** A header row can be added while the form is open and under the limit. */
    val canAddHeader: Boolean get() = headers.size < MCP_MAX_HEADERS && addedId == null && !adding

    override fun toString(): String =
        "AddMcpServerUiState(editing=$editing, name=$name, url=$url, headers=${headers.size}, " +
            "urlSecrets=${urlSecrets.size}, adding=$adding, problem=$problem, addedId=$addedId, " +
            "testing=$testing, testResult=$testResult)"
}

/**
 * State holder for the add form, and for the edit form when [editing] is given. Every core call
 * runs on [io]. A saved server's secret values leave the state at once, and the test runs once
 * after the save.
 */
class AddMcpServerViewModel(
    private val gateway: McpGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    editing: McpServer? = null,
) : ViewModel() {
    private val mutableState = MutableStateFlow(initialState(editing))

    /** The screen state. */
    val state: StateFlow<AddMcpServerUiState> = mutableState.asStateFlow()

    /** The name changed. Ignored once the server is saved or while it saves. */
    fun onNameChange(text: String) = edit { copy(name = text) }

    /** The address changed. The placeholder fields follow the `${NAME}` names in the text. */
    fun onUrlChange(text: String) =
        edit { copy(url = text, urlSecrets = urlSecrets.syncedTo(text)) }

    /** The name of header row [index] changed. */
    fun onHeaderNameChange(
        index: Int,
        text: String,
    ) = edit { copy(headers = headers.updateAt(index) { it.copy(name = text) }) }

    /** The value of header row [index] changed. */
    fun onHeaderValueChange(
        index: Int,
        text: String,
    ) = edit { copy(headers = headers.updateAt(index) { it.copy(value = text) }) }

    /** Shows or hides the value of header row [index]. This only changes the display. */
    fun toggleReveal(index: Int) =
        edit { copy(headers = headers.updateAt(index) { it.copy(revealed = !it.revealed) }) }

    /** The value of the placeholder field [index] changed. */
    fun onUrlSecretValueChange(
        index: Int,
        text: String,
    ) = edit { copy(urlSecrets = urlSecrets.updateAt(index) { it.copy(value = text) }) }

    /** Shows or hides the value of placeholder field [index]. This only changes the display. */
    fun toggleUrlSecretReveal(index: Int) =
        edit {
            copy(urlSecrets = urlSecrets.updateAt(index) { it.copy(revealed = !it.revealed) })
        }

    /** Adds an empty header row, up to the limit. */
    fun addHeader() {
        if (!mutableState.value.canAddHeader) return
        edit { copy(headers = headers + HeaderDraft()) }
    }

    /** Removes header row [index]. */
    fun removeHeader(index: Int) =
        edit { copy(headers = headers.filterIndexed { i, _ -> i != index }) }

    /** The user closed the problem banner. */
    fun dismissProblem() {
        mutableState.update { it.copy(problem = null) }
    }

    /**
     * Saves the server, then clears the secret values from the state, then runs one test. A
     * failed save keeps the form as it was, so the person can fix it.
     */
    fun add() {
        val typed = mutableState.value
        if (!typed.canAdd) return
        mutableState.update { it.copy(adding = true, problem = null) }
        viewModelScope.launch {
            callCore(io) { save(typed) }
                .onSuccess { id -> onSaved(id) }
                .onFailure { failure ->
                    mutableState.update { it.copy(adding = false, problem = failure.mcpProblem()) }
                }
        }
    }

    /** Sends the form to the gateway: a new server, or the changes to the one being edited. */
    private fun save(typed: AddMcpServerUiState): String {
        val editingId = typed.editingId
        if (editingId == null) {
            return gateway.add(
                typed.name,
                typed.url,
                typed.headers.map { McpHeader(it.name, it.value) },
                typed.urlSecrets.map { McpUrlSecret(it.name, it.value) },
            )
        }
        gateway.update(
            McpServerUpdate(
                id = editingId,
                name = typed.name,
                url = typed.url,
                command = null,
                args = null,
                headers = typed.headers.map { McpSecretUpdate(it.name, it.value.keptAsNull()) },
                env = emptyList(),
                urlSecrets =
                    typed.urlSecrets.map { McpSecretUpdate(it.name, it.value.keptAsNull()) },
            ),
        )
        return editingId
    }

    private suspend fun onSaved(id: String) {
        mutableState.update {
            it.copy(
                adding = false,
                addedId = id,
                headers = emptyList(),
                urlSecrets = it.urlSecrets.map { draft -> draft.copy(value = "") },
                testing = true,
            )
        }
        val result =
            callCore(io) { gateway.test(id, "") }
                .fold(
                    onSuccess = { McpTestResult.Connected(it) },
                    onFailure = { McpTestResult.Failed },
                )
        mutableState.update { it.copy(testing = false, testResult = result) }
    }

    private fun edit(change: AddMcpServerUiState.() -> AddMcpServerUiState) {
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
        /** Builds the add form model with [gateway]. */
        fun factory(gateway: McpGateway) =
            viewModelFactory { initializer { AddMcpServerViewModel(gateway) } }

        /** Builds the edit form for [server], prefilled from the saved names. */
        fun factory(
            gateway: McpGateway,
            server: McpServer,
        ) = viewModelFactory { initializer { AddMcpServerViewModel(gateway, editing = server) } }
    }
}

/**
 * A secret field is valid when it holds a valid value. An empty field is valid only when it keeps
 * a saved value of the same name.
 */
private fun secretAllowed(
    value: String,
    keepable: Boolean,
): Boolean = if (value.isEmpty()) keepable else isValidHeaderValue(value)

private fun List<String>.containsName(name: String): Boolean =
    any { it.equals(name, ignoreCase = true) }

/** An empty field means "keep the saved value", so it becomes null in an update. */
private fun String.keptAsNull(): String? = if (isEmpty()) null else this

/** Keeps the draft of each name that is still in [url], and adds an empty draft for a new name. */
private fun List<UrlSecretDraft>.syncedTo(url: String): List<UrlSecretDraft> {
    val existing = associateBy { it.name }
    return urlSecretNames(url).map { existing[it] ?: UrlSecretDraft(name = it) }
}

private fun initialState(server: McpServer?): AddMcpServerUiState =
    if (server == null) {
        AddMcpServerUiState()
    } else {
        AddMcpServerUiState(
            editingId = server.id,
            name = server.name,
            url = server.url,
            headers = server.headerNames.map { HeaderDraft(name = it) },
            urlSecrets = server.urlSecretNames.map { UrlSecretDraft(name = it) },
            savedHeaderNames = server.headerNames,
            savedUrlSecretNames = server.urlSecretNames,
        )
    }

private fun <T> List<T>.updateAt(
    index: Int,
    change: (T) -> T,
): List<T> = mapIndexed { i, draft -> if (i == index) change(draft) else draft }
