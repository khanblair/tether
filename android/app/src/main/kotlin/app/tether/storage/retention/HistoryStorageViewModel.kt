package app.tether.storage.retention

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.providers.callCore
import app.tether.storage.ProjectStorage
import app.tether.storage.Retention
import app.tether.storage.StorageFailure
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * What the Sessions and history screen shows. [retention] is null until the first read.
 * [projects] lists only the projects whose chats take space, largest first. [pendingDays] is a
 * shorter choice that waits for the confirmation sheet.
 */
data class HistoryStorageUiState(
    val retention: Retention? = null,
    val projects: List<ProjectStorage> = emptyList(),
    val pendingDays: Int? = null,
    val failure: StorageFailure? = null,
)

/**
 * Reads the chat history choice and the space each project's chats take. A shorter choice than
 * the saved one waits for confirmation before it is saved. Core calls run on [io].
 */
class HistoryStorageViewModel(
    private val gateway: StorageGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(HistoryStorageUiState())

    /** The screen state. */
    val state: StateFlow<HistoryStorageUiState> = mutableState.asStateFlow()

    init {
        load()
    }

    /** Reads the saved choice and the project list again. */
    fun load() {
        viewModelScope.launch {
            callCore(io) {
                val projects =
                    gateway
                        .projects()
                        .filter { it.historyBytes > 0L }
                        .sortedByDescending { it.historyBytes }
                gateway.retention() to projects
            }.onSuccess { (saved, projects) ->
                mutableState.update {
                    it.copy(retention = saved, projects = projects, failure = null)
                }
            }.onFailure { error ->
                mutableState.update { it.copy(failure = storageFailureOf(error)) }
            }
        }
    }

    /**
     * Chooses a chat history period. A longer or "for ever" choice saves at once. A shorter one
     * waits for [confirmShorterChoice], because it deletes old chats when the app starts.
     */
    fun chooseHistoryDays(days: Int) {
        val current = state.value.retention?.historyDays ?: return
        if (days == current) return
        if (isShorterChoice(days, current)) {
            mutableState.update { it.copy(pendingDays = days, failure = null) }
        } else {
            save(days)
        }
    }

    /** Saves the shorter choice that the user confirmed. */
    fun confirmShorterChoice() {
        val days = state.value.pendingDays ?: return
        mutableState.update { it.copy(pendingDays = null) }
        save(days)
    }

    /** Drops the shorter choice without saving it. */
    fun dismissShorterChoice() {
        mutableState.update { it.copy(pendingDays = null) }
    }

    /** Saves a chat history choice and keeps the Rewind data choice as it is. */
    private fun save(days: Int) {
        viewModelScope.launch {
            callCore(io) {
                val saved = gateway.retention()
                val updated = saved.copy(historyDays = days)
                gateway.setRetention(updated)
                updated
            }.onSuccess { updated ->
                mutableState.update { it.copy(retention = updated, failure = null) }
            }.onFailure { error ->
                mutableState.update { it.copy(failure = storageFailureOf(error)) }
            }
        }
    }
}
