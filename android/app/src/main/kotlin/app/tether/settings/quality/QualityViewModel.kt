package app.tether.settings.quality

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
 * State for the quality settings screen, for one project. Every core call runs on [io].
 *
 * A saved or reset limit takes effect on the next quality check, because the core reads its
 * settings for each run. No restart is needed. The screen reads the settings again after a change,
 * so it shows the value the core now holds. A failed change keeps the old value on screen.
 */
class QualityViewModel(
    private val gateway: QualityGateway,
    private val projectId: String?,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState =
        MutableStateFlow(
            QualityUiState(
                screen =
                    if (projectId == null) {
                        QualityScreenState.NoProject
                    } else {
                        QualityScreenState.Loading
                    },
            ),
        )

    /** The screen state. */
    val state: StateFlow<QualityUiState> = mutableState.asStateFlow()

    init {
        if (projectId != null) load()
    }

    /** Reads the rules and limits again after a failed read. */
    fun retry() {
        load()
    }

    /** Opens the edit sheet for [ruleId]. Only a rule with a numeric limit can be edited. */
    fun openEditor(ruleId: String) {
        val content = contentOrNull() ?: return
        val row = content.rowFor(ruleId)?.takeIf { it.threshold != null } ?: return
        mutableState.update {
            it.copy(editor = QualityEditor(row = row, text = row.limit?.toString().orEmpty()))
        }
    }

    /** Keeps what the person typed in the open sheet. It clears the last error. */
    fun editText(text: String) {
        updateEditor { it.copy(text = text, inputError = null, failure = null) }
    }

    /** Closes the edit sheet. Nothing is saved. */
    fun dismissEditor() {
        mutableState.update { it.copy(editor = null) }
    }

    /** Saves the typed limit. An invalid value shows its reason and is not sent to the core. */
    fun save() {
        val editor = mutableState.value.editor ?: return
        when (val parsed = parseQualityLimit(editor.text)) {
            is LimitParse.Invalid -> updateEditor { it.copy(inputError = parsed.error) }
            is LimitParse.Valid ->
                commit { project, key -> gateway.saveThreshold(project, key, parsed.value) }
        }
    }

    /** Removes the project's own limit, so the default applies again. */
    fun resetToDefault() {
        commit { project, key -> gateway.resetThreshold(project, key) }
    }

    private fun load() {
        val project = projectId ?: return
        mutableState.update { it.copy(screen = QualityScreenState.Loading) }
        viewModelScope.launch {
            readContent(project)
                .onSuccess { content ->
                    mutableState.update { it.copy(screen = QualityScreenState.Content(content)) }
                }.onFailure { error ->
                    mutableState.update {
                        it.copy(screen = QualityScreenState.Failed(error.toFailure()))
                    }
                }
        }
    }

    /** Runs one change for the open sheet's rule, then reads the settings again. */
    private fun commit(change: (String, String) -> Unit) {
        val editor = mutableState.value.editor?.takeUnless { it.saving }
        val project = projectId
        val key = editor?.row?.threshold?.key
        if (project != null && key != null) {
            updateEditor { it.copy(saving = true, failure = null) }
            viewModelScope.launch {
                callCore(io) { change(project, key) }
                    .onSuccess { finishChange(project) }
                    .onFailure { error ->
                        updateEditor { it.copy(saving = false, failure = error.toFailure()) }
                    }
            }
        }
    }

    private suspend fun finishChange(project: String) {
        val screen =
            readContent(project).fold(
                onSuccess = { QualityScreenState.Content(it) },
                onFailure = { QualityScreenState.Failed(it.toFailure()) },
            )
        mutableState.update { it.copy(editor = null, screen = screen) }
    }

    private suspend fun readContent(project: String): Result<QualityContent> =
        callCore(io) {
            buildQualityContent(gateway.builtInRules(), gateway.settings(project))
        }

    private fun contentOrNull(): QualityContent? =
        (mutableState.value.screen as? QualityScreenState.Content)?.content

    private fun updateEditor(transform: (QualityEditor) -> QualityEditor) {
        mutableState.update { state ->
            state.copy(editor = state.editor?.let(transform))
        }
    }

    companion object {
        /** Builds the quality model for [projectId], or for no project when it is null. */
        fun factory(
            gateway: QualityGateway,
            projectId: String?,
        ) = viewModelFactory {
            initializer {
                QualityViewModel(gateway = gateway, projectId = projectId)
            }
        }
    }
}

/** The failure a caught error stands for. Any error other than [QualityCallFailed] is unknown. */
private fun Throwable.toFailure(): QualityFailure =
    (this as? QualityCallFailed)?.failure ?: QualityFailure.Unknown
