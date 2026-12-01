package app.tether.storage.machine

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.storage.PackStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFreed
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The confirmation the packs screen can open. */
sealed interface PackSheet {
    /** Removes one installed pack version. */
    data class Remove(
        val pack: PackStorage,
    ) : PackSheet

    /** Removes every pack version except the newest of each pack. */
    data object Prune : PackSheet
}

/**
 * What the packs screen shows. [packs] is null until the first read, then sorted largest first.
 * [sheet] is the open confirmation, or null. [removedBytes] is the result of the last removal.
 */
data class PacksStorageState(
    val packs: List<PackStorage>? = null,
    val loadFailed: Boolean = false,
    val sheet: PackSheet? = null,
    val busy: Boolean = false,
    val failure: StorageFailure? = null,
    val removedBytes: Long? = null,
)

/** Reads the sandbox packs and runs the removals. Gateway calls run on [io]. */
class PacksStorageViewModel(
    private val gateway: StorageGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(PacksStorageState())

    /** The screen state. */
    val state: StateFlow<PacksStorageState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the pack list again. */
    fun refresh() {
        viewModelScope.launch {
            machineCall(io) { gateway.packs() }
                .onSuccess { packs ->
                    mutableState.update {
                        it.copy(packs = sortedPacks(packs), loadFailed = false)
                    }
                }.onFailure {
                    mutableState.update { it.copy(loadFailed = true) }
                }
        }
    }

    /** Opens the confirmation for removing [pack]. */
    fun askRemove(pack: PackStorage) {
        mutableState.update { it.copy(sheet = PackSheet.Remove(pack), failure = null) }
    }

    /** Opens the confirmation for removing the old versions. */
    fun askPrune() {
        mutableState.update { it.copy(sheet = PackSheet.Prune, failure = null) }
    }

    /** Closes the confirmation. A removal in progress keeps it open. */
    fun dismiss() {
        if (mutableState.value.busy) return
        mutableState.update { it.copy(sheet = null, failure = null) }
    }

    /** Runs the removal the open confirmation asks for. A call during a removal does nothing. */
    fun confirm() {
        val sheet = mutableState.value.sheet ?: return
        if (mutableState.value.busy) return
        mutableState.update { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            machineCall(io) { remove(sheet) }
                .onSuccess { freed -> finish(freed) }
                .onFailure { error ->
                    mutableState.update { it.copy(busy = false, failure = failureOf(error)) }
                }
        }
    }

    private fun remove(sheet: PackSheet): StorageFreed =
        when (sheet) {
            is PackSheet.Remove -> gateway.removePack(sheet.pack.id, sheet.pack.version)
            PackSheet.Prune -> gateway.prunePackVersions()
        }

    private fun finish(freed: StorageFreed) {
        mutableState.update {
            it.copy(busy = false, sheet = null, failure = null, removedBytes = freed.bytesFreed)
        }
        refresh()
    }

    companion object {
        /** The view model for the packs screen, reading through [gateway]. */
        fun factory(gateway: StorageGateway) =
            viewModelFactory { initializer { PacksStorageViewModel(gateway) } }
    }
}
