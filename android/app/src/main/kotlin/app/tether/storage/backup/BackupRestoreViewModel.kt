package app.tether.storage.backup

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.projectarchive.ArchiveFiles
import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.TempFile
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.IOException

/** The steps of Restore. Nothing live changes before [RestoreStep.Staged]. */
sealed interface RestoreStep {
    /** Nothing is picked yet. */
    data object Pick : RestoreStep

    /** The file is copied and checked. */
    data object Reading : RestoreStep

    /** The file is encrypted. [wrong] is true after a passphrase that did not work. */
    data class NeedPassphrase(
        val wrong: Boolean,
    ) : RestoreStep

    /** The backup is checked. The person chooses projects and confirms. */
    data class Preview(
        val preview: BackupPreview,
    ) : RestoreStep

    /** The restore is staged. It applies at the next app start. */
    data class Staged(
        val plan: RestorePlan,
    ) : RestoreStep

    /** The backup stopped. Nothing live changed. */
    data class Failed(
        val failure: BackupFailure,
        val cause: Throwable? = null,
    ) : RestoreStep
}

/** What the Restore card shows. [selected] holds the project ids to restore. */
@Immutable
data class BackupRestoreUiState(
    val step: RestoreStep = RestoreStep.Pick,
    val passphrase: String = "",
    val selected: Set<String> = emptySet(),
) {
    /** True when every project in the backup is selected. */
    val allSelected: Boolean
        get() {
            val total = previewIds(step).size
            return total > 0 && selected.size == total
        }
}

/** The project ids in the checked backup, or none before a backup is checked. */
internal fun previewIds(step: RestoreStep): List<String> =
    (step as? RestoreStep.Preview)
        ?.preview
        ?.projects
        ?.map { it.projectId }
        .orEmpty()

/**
 * Restores a backup in steps: copy the picked file to the cache, check it, ask for a passphrase
 * when needed, show what it holds, then stage the restore. Staging copies the data aside, so the
 * cache copy is deleted once staging works. Disk work runs on [io].
 */
class BackupRestoreViewModel(
    private val backup: BackupGateway,
    private val files: ArchiveFiles,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(BackupRestoreUiState())
    private var copy: TempFile? = null

    /** The screen state. */
    val state: StateFlow<BackupRestoreUiState> = mutableState.asStateFlow()

    /** The person picked [uri]. The file is copied to the cache and checked. */
    fun onPicked(uri: ArchiveUri) {
        discardCopy()
        mutableState.update { it.copy(step = RestoreStep.Reading) }
        viewModelScope.launch(io) {
            val temp =
                try {
                    files.copyIn(uri)
                } catch (error: IOException) {
                    val failed = RestoreStep.Failed(BackupFailure.Io, error)
                    mutableState.update { it.copy(step = failed) }
                    return@launch
                }
            copy = temp
            inspect(temp, passphrase = null)
        }
    }

    /** Checks the picked file again with the passphrase the person typed. */
    fun submitPassphrase() {
        val temp = copy ?: return
        val passphrase = state.value.passphrase
        if (passphrase.isEmpty()) return
        mutableState.update { it.copy(step = RestoreStep.Reading) }
        viewModelScope.launch(io) { inspect(temp, passphrase) }
    }

    /** Sets the passphrase field. */
    fun setPassphrase(value: String) {
        mutableState.update { it.copy(passphrase = value) }
    }

    /** Adds or removes one project from the restore. */
    fun toggleProject(projectId: String) {
        mutableState.update {
            val next =
                if (projectId in it.selected) it.selected - projectId else it.selected + projectId
            it.copy(selected = next)
        }
    }

    /** Selects every project in the backup, or none when all are selected. */
    fun toggleAllProjects() {
        mutableState.update {
            val all = previewIds(it.step).toSet()
            it.copy(selected = if (it.allSelected) emptySet() else all)
        }
    }

    /** Stages the restore with the projects chosen. Live data does not change yet. */
    fun confirmRestore() {
        val temp = copy ?: return
        val current = state.value
        val preview = (current.step as? RestoreStep.Preview)?.preview ?: return
        val selection = if (current.allSelected) null else current.selected.toList()
        val passphrase = passphraseFor(preview, current.passphrase)
        mutableState.update { it.copy(step = RestoreStep.Reading) }
        viewModelScope.launch(io) {
            val step =
                try {
                    RestoreStep.Staged(backup.stageRestore(temp.path, passphrase, selection))
                } catch (error: BackupFailureException) {
                    RestoreStep.Failed(error.failure, error)
                }
            if (step is RestoreStep.Staged) discardCopy()
            mutableState.update { it.copy(step = step) }
        }
    }

    /** Removes a staged restore, or stops an unfinished one. Live data never changed. */
    fun cancel() {
        viewModelScope.launch(io) {
            try {
                backup.cancelStagedRestore()
            } catch (error: BackupFailureException) {
                mutableState.update { it.copy(step = RestoreStep.Failed(error.failure, error)) }
                return@launch
            }
            discardCopy()
            mutableState.value = BackupRestoreUiState()
        }
    }

    /** Clears a failed attempt so the person can pick a file again. */
    fun startOver() {
        discardCopy()
        mutableState.value = BackupRestoreUiState()
    }

    override fun onCleared() {
        discardCopy()
    }

    private fun inspect(
        temp: TempFile,
        passphrase: String?,
    ) {
        val step =
            try {
                val preview = backup.inspectBackup(temp.path, passphrase)
                mutableState.update {
                    it.copy(selected = preview.projects.map { p -> p.projectId }.toSet())
                }
                RestoreStep.Preview(preview)
            } catch (error: BackupFailureException) {
                failedStep(error)
            }
        mutableState.update { it.copy(step = step) }
    }

    private fun failedStep(error: BackupFailureException): RestoreStep =
        if (error.failure == BackupFailure.PassphraseRequired ||
            error.failure == BackupFailure.WrongPassphrase
        ) {
            RestoreStep.NeedPassphrase(wrong = error.failure == BackupFailure.WrongPassphrase)
        } else {
            RestoreStep.Failed(error.failure, error)
        }

    /** The passphrase for the core: only when the backup is encrypted. */
    private fun passphraseFor(
        preview: BackupPreview,
        typed: String,
    ): String? = if (preview.encrypted) typed else null

    private fun discardCopy() {
        copy?.let { files.delete(it) }
        copy = null
    }
}
