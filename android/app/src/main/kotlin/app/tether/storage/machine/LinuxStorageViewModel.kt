package app.tether.storage.machine

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.storage.LinuxStorage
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

/** The sheet the Linux mode screen can open. Null means no sheet. */
enum class LinuxSheet { RemoveDownload, RemovePrevious, RemoveAll }

/**
 * What the Linux mode screen shows. [usage] is null until the first read. [sheet] is the open
 * confirmation. [linuxRunning] is true while a shell or server runs, so full removal is blocked.
 * [removedBytes] is the result of the last removal. [failure] is the last failed removal.
 */
data class LinuxStorageState(
    val usage: LinuxStorage? = null,
    val loadFailed: Boolean = false,
    val sheet: LinuxSheet? = null,
    val linuxRunning: Boolean = false,
    val busy: Boolean = false,
    val failure: StorageFailure? = null,
    val removedBytes: Long? = null,
)

/**
 * Reads the Linux mode storage and runs its removals. Gateway calls run on [io]. A full removal
 * never runs while [linuxInUse] is true. [onLinuxRemoved] runs after the full removal succeeds.
 */
class LinuxStorageViewModel(
    private val gateway: StorageGateway,
    private val linuxInUse: () -> Boolean,
    private val onLinuxRemoved: () -> Unit,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(LinuxStorageState())

    /** The screen state. */
    val state: StateFlow<LinuxStorageState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the usage again. */
    fun refresh() {
        viewModelScope.launch {
            machineCall(io) { gateway.linuxUsage() }
                .onSuccess { usage ->
                    mutableState.update { it.copy(usage = usage, loadFailed = false) }
                }.onFailure {
                    mutableState.update { it.copy(loadFailed = true) }
                }
        }
    }

    /** Opens the confirmation for [sheet]. A full removal records whether Linux is running. */
    fun open(sheet: LinuxSheet) {
        mutableState.update {
            it.copy(
                sheet = sheet,
                linuxRunning = sheet == LinuxSheet.RemoveAll && linuxInUse(),
                failure = null,
            )
        }
    }

    /** Closes the confirmation. A removal in progress keeps it open. */
    fun dismiss() {
        if (mutableState.value.busy) return
        mutableState.update { it.copy(sheet = null, linuxRunning = false, failure = null) }
    }

    /** Runs the removal the open confirmation asks for. A running Linux blocks a full removal. */
    fun confirm() {
        val sheet = mutableState.value.sheet ?: return
        if (mutableState.value.busy) return
        start(sheet)
    }

    private fun start(sheet: LinuxSheet) {
        if (sheet == LinuxSheet.RemoveAll && linuxInUse()) {
            mutableState.update { it.copy(linuxRunning = true) }
            return
        }
        mutableState.update { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            machineCall(io) { remove(sheet) }
                .onSuccess { freed -> finish(sheet, freed) }
                .onFailure { error ->
                    mutableState.update { it.copy(busy = false, failure = failureOf(error)) }
                }
        }
    }

    private fun remove(sheet: LinuxSheet): StorageFreed =
        when (sheet) {
            LinuxSheet.RemoveDownload -> gateway.removeLinuxDownloadCache()
            LinuxSheet.RemovePrevious -> gateway.removeLinuxPreviousRoot()
            LinuxSheet.RemoveAll -> gateway.removeLinuxMode()
        }

    private fun finish(
        sheet: LinuxSheet,
        freed: StorageFreed,
    ) {
        mutableState.update {
            it.copy(
                busy = false,
                sheet = null,
                linuxRunning = false,
                failure = null,
                removedBytes = freed.bytesFreed,
            )
        }
        if (sheet == LinuxSheet.RemoveAll) onLinuxRemoved()
        refresh()
    }

    companion object {
        /** The view model for the Linux mode screen, reading through [gateway]. */
        fun factory(
            gateway: StorageGateway,
            linuxInUse: () -> Boolean,
            onLinuxRemoved: () -> Unit,
        ) = viewModelFactory {
            initializer { LinuxStorageViewModel(gateway, linuxInUse, onLinuxRemoved) }
        }
    }
}
