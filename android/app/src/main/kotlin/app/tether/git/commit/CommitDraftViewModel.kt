package app.tether.git.commit

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.git.GitFailureException
import app.tether.git.GitGateway
import app.tether.git.gitFailure
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * State holder for the commit sheet of one project. It loads a drafted message when it opens,
 * checks the text again after every edit, and commits it on [commit]. Every core call runs on
 * [io].
 */
class CommitDraftViewModel(
    private val projectId: String,
    private val gateway: GitGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(CommitDraftUiState())
    private var checkJob: Job? = null

    /** The sheet state. */
    val state: StateFlow<CommitDraftUiState> = mutableState.asStateFlow()

    init {
        loadDraft()
    }

    /** Asks the core for a draft again. Also used by Try again after a failure. */
    fun retryDraft() {
        loadDraft()
    }

    /**
     * Commits the message in the field. Nothing happens unless [CommitDraftUiState.canCommit] is
     * true, so a second tap during the commit does nothing. A failure keeps the sheet open.
     */
    fun commit() {
        val current = mutableState.value
        if (!current.canCommit) return
        mutableState.update {
            it.copy(committing = true, commitFailure = null, commitFindings = emptyList())
        }
        viewModelScope.launch {
            val outcome = callCore(io) { gateway.commit(projectId, current.message) }
            outcome.fold(
                onSuccess = { id ->
                    mutableState.update { it.copy(committing = false, committedId = id) }
                },
                onFailure = { error ->
                    mutableState.update {
                        it.copy(
                            committing = false,
                            commitFailure = error.gitFailure(),
                            commitFindings = (error as? GitFailureException)?.findings.orEmpty(),
                        )
                    }
                },
            )
        }
    }

    /** The user changed the text. The text is checked again at once. */
    fun onMessageChange(text: String) {
        mutableState.update { it.copy(message = text) }
        recheck(text)
    }

    private fun loadDraft() {
        mutableState.update { it.copy(phase = DraftPhase.Loading) }
        viewModelScope.launch {
            val outcome = callCore(io) { gateway.draftCommitMessage(projectId) }
            outcome.fold(
                onSuccess = { draft -> applyDraft(draft) },
                onFailure = { mutableState.update { it.copy(phase = DraftPhase.Failed) } },
            )
        }
    }

    /** Fills the field with [draft] unless the user already typed something in a failed draft. */
    private fun applyDraft(draft: String) {
        val text = mutableState.value.message.ifBlank { draft }
        mutableState.update { it.copy(phase = DraftPhase.Ready, message = text) }
        recheck(text)
    }

    private fun recheck(text: String) {
        checkJob?.cancel()
        if (text.isBlank()) {
            mutableState.update {
                it.copy(findings = emptyList(), checkedMessage = text, checkFailed = false)
            }
            return
        }
        checkJob =
            viewModelScope.launch {
                val outcome = callCore(io) { gateway.checkCommitMessage(projectId, text) }
                outcome.fold(
                    onSuccess = { found ->
                        mutableState.update {
                            it.copy(findings = found, checkedMessage = text, checkFailed = false)
                        }
                    },
                    onFailure = {
                        mutableState.update {
                            it.copy(
                                findings = emptyList(),
                                checkedMessage = text,
                                checkFailed = true,
                            )
                        }
                    },
                )
            }
    }
}
