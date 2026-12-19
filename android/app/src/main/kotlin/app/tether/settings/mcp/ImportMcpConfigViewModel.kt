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

/** The four steps of the import sheet, in order. */
enum class McpImportStep {
    Paste,
    Preview,
    Importing,
    Done,
}

/**
 * State of the import sheet. [pastedText] may hold literal keys, and [values] holds typed secret
 * values, so [toString] shows only their sizes.
 */
@Immutable
data class ImportMcpConfigUiState(
    val step: McpImportStep = McpImportStep.Paste,
    val pastedText: String = "",
    val previewing: Boolean = false,
    val preview: McpImportPreview? = null,
    val values: Map<String, String> = emptyMap(),
    val previewProblem: McpProblem? = null,
    val importProblem: McpProblem? = null,
    val results: List<McpImportedRow> = emptyList(),
) {
    /** Preview is possible for a non-blank paste that is not being read yet. */
    val canPreview: Boolean
        get() = step == McpImportStep.Paste && pastedText.isNotBlank() && !previewing

    /**
     * Import is possible when every variable has a value and at least one server is valid. A
     * config with no valid server cannot be imported.
     */
    val canImport: Boolean
        get() {
            val current = preview ?: return false
            return step == McpImportStep.Preview &&
                current.validCount > 0 &&
                current.variables.all { !values[it].isNullOrEmpty() }
        }

    override fun toString(): String =
        "ImportMcpConfigUiState(step=$step, pastedChars=${pastedText.length}, " +
            "previewing=$previewing, servers=${preview?.servers?.size}, " +
            "values=${values.size}, previewProblem=$previewProblem, " +
            "importProblem=$importProblem, results=${results.size})"
}

/**
 * State holder for the paste-config sheet. Every core call runs on [io]. The pasted text and the
 * typed values leave the state as soon as the import starts. Each remote server is tested once,
 * one after the other, after the import.
 */
class ImportMcpConfigViewModel(
    private val gateway: McpGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ImportMcpConfigUiState())

    /** The screen state. */
    val state: StateFlow<ImportMcpConfigUiState> = mutableState.asStateFlow()

    /** The pasted text changed. Ignored while the config is read or after the preview. */
    fun onPasteChange(text: String) {
        mutableState.update {
            if (it.step != McpImportStep.Paste || it.previewing) {
                it
            } else {
                it.copy(pastedText = text, previewProblem = null)
            }
        }
    }

    /** Reads the pasted config on the device and shows what it would import. */
    fun preview() {
        val typed = state.value
        if (!typed.canPreview) return
        val text = typed.pastedText
        mutableState.update { it.copy(previewing = true, previewProblem = null) }
        viewModelScope.launch {
            callCore(io) { gateway.previewConfig(text) }
                .onSuccess { preview ->
                    mutableState.update {
                        it.copy(
                            previewing = false,
                            step = McpImportStep.Preview,
                            preview = preview,
                            values = emptyMap(),
                        )
                    }
                }.onFailure { failure ->
                    mutableState.update {
                        it.copy(previewing = false, previewProblem = failure.mcpProblem())
                    }
                }
        }
    }

    /** Goes back to the paste step. The pasted text stays, so it can be edited. */
    fun editConfig() {
        mutableState.update {
            if (it.step != McpImportStep.Preview) {
                it
            } else {
                it.copy(step = McpImportStep.Paste, preview = null, values = emptyMap())
            }
        }
    }

    /** The typed value of variable [name] changed. */
    fun onValueChange(
        name: String,
        value: String,
    ) {
        mutableState.update {
            if (it.step != McpImportStep.Preview) {
                it
            } else {
                it.copy(values = it.values + (name to value))
            }
        }
    }

    /** Imports every valid server, then tests each remote one once. Ignored unless possible. */
    fun importConfig() {
        val typed = state.value
        if (!typed.canImport) return
        val preview = typed.preview ?: return
        val text = typed.pastedText
        val entries =
            preview.variables.map { McpEnvironmentEntry(it, typed.values.getValue(it)) }
        mutableState.update {
            it.copy(
                step = McpImportStep.Importing,
                pastedText = "",
                values = emptyMap(),
                importProblem = null,
            )
        }
        viewModelScope.launch {
            callCore(io) { gateway.importConfig(text, entries) }
                .onSuccess { results -> finish(results, preview.servers) }
                .onFailure { failure ->
                    mutableState.update {
                        it.copy(
                            step = McpImportStep.Paste,
                            preview = null,
                            importProblem = failure.mcpProblem(),
                        )
                    }
                }
        }
    }

    /** The user closed the problem banner. */
    fun dismissProblem() {
        mutableState.update { it.copy(previewProblem = null, importProblem = null) }
    }

    /** Tests each saved remote server once, then shows the Done step. */
    private suspend fun finish(
        results: List<McpImportResult>,
        servers: List<McpImportServer>,
    ) {
        val byName = servers.associateBy { it.name }
        val rows =
            results.map { result ->
                val id = result.serverId
                val server = byName[result.name]
                val outcome =
                    when {
                        id == null -> McpImportOutcome.Skipped
                        server == null || server.isStdio -> McpImportOutcome.Saved
                        else -> testRemote(id)
                    }
                McpImportedRow(result.name, outcome, result.problem)
            }
        mutableState.update {
            it.copy(step = McpImportStep.Done, results = rows)
        }
    }

    private suspend fun testRemote(id: String): McpImportOutcome =
        callCore(io) { gateway.test(id, "") }
            .fold(
                onSuccess = { McpImportOutcome.Connected(it) },
                onFailure = { McpImportOutcome.Failed },
            )

    companion object {
        /** Builds the import model with [gateway]. */
        fun factory(gateway: McpGateway) =
            viewModelFactory { initializer { ImportMcpConfigViewModel(gateway) } }
    }
}
