package app.tether.storage.retention

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.providers.callCore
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

private const val FOREVER_DAYS = 0

/** What a cleanup action gave back. */
sealed interface RewindOutcome {
    /** The action freed [bytes]. */
    data class Removed(
        val bytes: Long,
    ) : RewindOutcome

    /** The action found nothing to free. */
    data object NothingToRemove : RewindOutcome
}

/**
 * What the Rewind data screen shows. [retention] is null until the first read. [outcome] is the
 * result of the last cleanup. [confirmRemoveOlder] opens the confirmation sheet.
 */
data class RewindStorageUiState(
    val retention: Retention? = null,
    val sizeBytes: Long = 0L,
    val busy: Boolean = false,
    val outcome: RewindOutcome? = null,
    val failure: StorageFailure? = null,
    val confirmRemoveOlder: Boolean = false,
) {
    /** True when a time is chosen, so older data can be removed. For ever keeps everything. */
    val canRemoveOlder: Boolean
        get() = retention != null && retention.checkpointDays != FOREVER_DAYS
}

private data class RewindSnapshot(
    val retention: Retention,
    val sizeBytes: Long,
)

/**
 * Reads the Rewind data settings and runs the cleanup actions. Core calls run on [io]. The size
 * is read through [usageBytes], so the screen does not depend on the app's storage source.
 */
class RewindStorageViewModel(
    private val gateway: StorageGateway,
    private val usageBytes: () -> Long,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
    private val mutableState = MutableStateFlow(RewindStorageUiState())

    /** The screen state. */
    val state: StateFlow<RewindStorageUiState> = mutableState.asStateFlow()

    init {
        load()
    }

    /** Reads the saved choice and the size again. */
    fun load() {
        viewModelScope.launch {
            callCore(io) { RewindSnapshot(gateway.retention(), usageBytes()) }
                .onSuccess { snapshot ->
                    mutableState.update { current ->
                        current.copy(
                            retention = snapshot.retention,
                            sizeBytes = snapshot.sizeBytes,
                            failure = null,
                        )
                    }
                }.onFailure { error ->
                    mutableState.update { it.copy(failure = storageFailureOf(error)) }
                }
        }
    }

    /** Saves a new Rewind data choice and keeps the chat history choice as it is. */
    fun chooseCheckpointDays(days: Int) {
        val current = state.value.retention ?: return
        if (current.checkpointDays == days) return
        viewModelScope.launch {
            callCore(io) {
                val saved = gateway.retention()
                val updated = saved.copy(checkpointDays = days)
                gateway.setRetention(updated)
                updated
            }.onSuccess { updated ->
                mutableState.update { it.copy(retention = updated, failure = null) }
            }.onFailure { error ->
                mutableState.update { it.copy(failure = storageFailureOf(error)) }
            }
        }
    }

    /** Frees the saved files that no checkpoint refers to. */
    fun removeUnusedData() {
        startAction { gateway.pruneUnusedRewindData().bytesFreed }
    }

    /** Opens the confirmation for removing older data. Nothing happens for "For ever". */
    fun requestRemoveOlder() {
        if (!state.value.canRemoveOlder || state.value.busy) return
        mutableState.update { it.copy(confirmRemoveOlder = true) }
    }

    /** Closes the confirmation without removing anything. */
    fun dismissRemoveOlder() {
        mutableState.update { it.copy(confirmRemoveOlder = false) }
    }

    /** Removes the files of turns older than the chosen time. Only runs after the confirmation. */
    fun confirmRemoveOlder() {
        mutableState.update { it.copy(confirmRemoveOlder = false) }
        if (!state.value.canRemoveOlder) return
        val nowMs = now()
        startAction { gateway.applyRetention(nowMs).blobBytesFreed }
    }

    /** Runs one cleanup, then reads the size again and shows what it freed. */
    private fun startAction(action: () -> Long) {
        if (state.value.busy) return
        mutableState.update { it.copy(busy = true, failure = null, outcome = null) }
        viewModelScope.launch {
            callCore(io) { action() to usageBytes() }
                .onSuccess { (freed, size) ->
                    mutableState.update {
                        it.copy(busy = false, sizeBytes = size, outcome = outcomeOf(freed))
                    }
                }.onFailure { error ->
                    mutableState.update {
                        it.copy(busy = false, failure = storageFailureOf(error))
                    }
                }
        }
    }

    private fun outcomeOf(freedBytes: Long): RewindOutcome =
        if (freedBytes == 0L) RewindOutcome.NothingToRemove else RewindOutcome.Removed(freedBytes)
}
