package app.tether.storage.backup

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.projectarchive.ArchiveFiles
import app.tether.projectarchive.ArchiveUri
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.IOException
import java.time.ZoneId

/** Why Create is off. The screen shows the matching line under the options. */
enum class CreateBlock {
    NothingSelected,
    PassphraseTooShort,
    PassphraseMismatch,
}

/** The steps of Create. */
sealed interface CreateStep {
    /** The options are shown and the person can change them. */
    data object Editing : CreateStep

    /** The backup is written to the cache, then copied to the chosen file. */
    data object Saving : CreateStep

    /** The backup is saved and checked. */
    data class Done(
        val summary: BackupSummary,
    ) : CreateStep

    /** The backup stopped. Nothing was saved. [cause] is the error that stopped it. */
    data class Failed(
        val failure: BackupFailure,
        val cause: Throwable? = null,
    ) : CreateStep
}

/** What the Create card shows. [selected] holds the ids of the projects in the backup. */
@Immutable
data class BackupCreateUiState(
    val loading: Boolean = true,
    val projects: List<ProjectStorage> = emptyList(),
    val selected: Set<String> = emptySet(),
    val includeHistory: Boolean = true,
    val passphraseOn: Boolean = false,
    val passphrase: String = "",
    val confirm: String = "",
    val step: CreateStep = CreateStep.Editing,
) {
    /** True when every project is in the backup. */
    val allSelected: Boolean
        get() = projects.isNotEmpty() && selected.size == projects.size
}

/** Why Create is off, or null when it can start. */
internal fun createBlockFor(state: BackupCreateUiState): CreateBlock? =
    when {
        state.projects.isNotEmpty() && state.selected.isEmpty() -> CreateBlock.NothingSelected
        !state.passphraseOn -> null
        state.passphrase.length < MIN_PASSPHRASE_LENGTH -> CreateBlock.PassphraseTooShort
        state.passphrase != state.confirm -> CreateBlock.PassphraseMismatch
        else -> null
    }

/** The core request for the current options. Every project is sent as null. */
internal fun requestFor(state: BackupCreateUiState): BackupRequest {
    val everyProject = state.allSelected || state.projects.isEmpty()
    val chosen = if (everyProject) null else state.selected.toList()
    return BackupRequest(
        projectIds = chosen,
        includeHistory = state.includeHistory,
        passphrase = if (state.passphraseOn) state.passphrase else null,
    )
}

/**
 * Creates an in-app backup. The core writes to a cache file first, then the file is copied to the
 * URI the person picked and the cache file is deleted. Disk work runs on [io].
 */
class BackupCreateViewModel(
    private val storage: StorageGateway,
    private val backup: BackupGateway,
    private val files: ArchiveFiles,
    private val nowMs: () -> Long,
    private val zone: ZoneId,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(BackupCreateUiState())

    /** The screen state. */
    val state: StateFlow<BackupCreateUiState> = mutableState.asStateFlow()

    init {
        viewModelScope.launch(io) {
            val projects = storage.projects()
            mutableState.update {
                it.copy(
                    loading = false,
                    projects = projects,
                    selected = projects.map { project -> project.projectId }.toSet(),
                )
            }
        }
    }

    /** The name to suggest in the save picker, for the day in the app's time zone. */
    fun suggestedFileName(): String = backupFileName(nowMs(), zone)

    /** Adds or removes one project from the backup. */
    fun toggleProject(projectId: String) {
        mutableState.update {
            val next =
                if (projectId in it.selected) it.selected - projectId else it.selected + projectId
            it.copy(selected = next)
        }
    }

    /** Selects every project, or none when all are selected. */
    fun toggleAllProjects() {
        mutableState.update {
            val all = it.projects.map { project -> project.projectId }.toSet()
            it.copy(selected = if (it.allSelected) emptySet() else all)
        }
    }

    /** Keeps or drops the chat history in the backup. */
    fun setIncludeHistory(include: Boolean) {
        mutableState.update { it.copy(includeHistory = include) }
    }

    /** Turns the passphrase on or off. Turning it off clears both fields. */
    fun setPassphraseOn(on: Boolean) {
        mutableState.update {
            if (on) {
                it.copy(passphraseOn = true)
            } else {
                it.copy(passphraseOn = false, passphrase = "", confirm = "")
            }
        }
    }

    /** Sets the passphrase field. */
    fun setPassphrase(value: String) {
        mutableState.update { it.copy(passphrase = value) }
    }

    /** Sets the confirm field. */
    fun setConfirm(value: String) {
        mutableState.update { it.copy(confirm = value) }
    }

    /** Clears a finished or failed result so the options show again. */
    fun dismissResult() {
        mutableState.update { it.copy(step = CreateStep.Editing) }
    }

    /** Writes the backup and copies it to [uri], the file the person picked. */
    fun onPicked(uri: ArchiveUri) {
        val current = state.value
        if (createBlockFor(current) != null || current.step == CreateStep.Saving) return
        mutableState.update { it.copy(step = CreateStep.Saving) }
        val request = requestFor(current)
        viewModelScope.launch(io) {
            val temp = files.reserveExport()
            val step =
                try {
                    val summary = backup.createBackup(temp.path, request)
                    files.copyOut(temp, uri)
                    CreateStep.Done(summary)
                } catch (error: BackupFailureException) {
                    CreateStep.Failed(error.failure, error)
                } catch (error: IOException) {
                    CreateStep.Failed(BackupFailure.Io, error)
                } finally {
                    files.delete(temp)
                }
            mutableState.update { it.copy(step = step) }
        }
    }
}
