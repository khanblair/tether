package app.tether.storage.archive

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.projectarchive.ArchiveFiles
import app.tether.projectarchive.ArchiveResult
import app.tether.projectarchive.ArchiveUri
import app.tether.projectarchive.ProjectArchiveGateway
import app.tether.projectarchive.TempFile
import app.tether.storage.ArchiveVerify
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The steps of Archive to file. Nothing is removed before [Confirm]. */
sealed interface ArchiveToFileStep {
    /** The explanation, the include switch, and the save button. */
    data object Explain : ArchiveToFileStep

    /** The zip is written, copied to the chosen place, and checked. */
    data object Saving : ArchiveToFileStep

    /** The saved copy matches. The person must confirm before anything is removed. */
    data class Confirm(
        val verify: ArchiveVerify,
        val savedName: String,
        val savedBytes: Long,
    ) : ArchiveToFileStep

    /** The project files are removed. [freedBytes] is what came back. */
    data class Done(
        val freedBytes: Long,
    ) : ArchiveToFileStep

    /** The archive stopped. The project is untouched. */
    data class Failed(
        val problem: ArchiveProblem,
    ) : ArchiveToFileStep
}

/** What the Archive to file sheet shows. [removing] is true while the files are removed. */
@Immutable
data class ArchiveToFileUiState(
    val projectName: String = "",
    val suggestedName: String = "",
    val includeIgnored: Boolean = false,
    val step: ArchiveToFileStep = ArchiveToFileStep.Explain,
    val removing: Boolean = false,
)

/**
 * Archive to file: export the project to a zip, copy it to the place the person chose, read the
 * copy back and compare its SHA-256, then remove the project files on the person's confirmation.
 * [hashFile] and [clock] are injected so tests need no real files. Temp files are deleted in
 * every outcome.
 */
class ArchiveToFileViewModel(
    private val projectId: String,
    projectName: String,
    private val storage: StorageGateway,
    private val projects: ProjectArchiveGateway,
    private val files: ArchiveFiles,
    private val clock: () -> Long = System::currentTimeMillis,
    private val hashFile: (TempFile) -> String = { sha256OfFile(it.path) },
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState =
        MutableStateFlow(
            ArchiveToFileUiState(
                projectName = projectName,
                suggestedName = suggestedArchiveName(projectName),
            ),
        )

    /** The screen state. */
    val state: StateFlow<ArchiveToFileUiState> = mutableState.asStateFlow()

    /** The zip written by the export. Kept from the save until removal, a close, or a failure. */
    @Volatile
    private var staging: TempFile? = null

    @Volatile
    private var cancelRequested = false

    /** Turns "Include files your .gitignore hides" on or off. Only on the Explain step. */
    fun onIncludeIgnoredChange(includeIgnored: Boolean) {
        if (mutableState.value.step != ArchiveToFileStep.Explain) return
        mutableState.update { it.copy(includeIgnored = includeIgnored) }
    }

    /** The person chose [uri] as the place to save. Starts the save and check. */
    fun onDestinationChosen(uri: ArchiveUri) {
        val current = mutableState.value
        if (current.step != ArchiveToFileStep.Explain) return
        cancelRequested = false
        mutableState.update { it.copy(step = ArchiveToFileStep.Saving) }
        viewModelScope.launch(io) {
            val next = saveAndCheck(uri, current.includeIgnored)
            mutableState.update { it.copy(step = next) }
        }
    }

    /**
     * The person closed the sheet. While a save runs it stops at its next step and deletes its
     * temp files. While the files are removed, close does nothing.
     */
    fun onClose() {
        val current = mutableState.value
        if (current.removing) return
        if (current.step == ArchiveToFileStep.Saving) {
            cancelRequested = true
            return
        }
        mutableState.update { it.copy(step = ArchiveToFileStep.Explain) }
        viewModelScope.launch(io) { dropStaging() }
    }

    /** The person confirmed the removal. Runs once. Only on the Confirm step. */
    fun onRemoveFiles() {
        val current = mutableState.value
        val confirm = current.step as? ArchiveToFileStep.Confirm
        val zip = staging
        if (confirm == null || zip == null || current.removing) return
        mutableState.update { it.copy(removing = true) }
        viewModelScope.launch(io) {
            val next = removeFiles(zip, confirm, current.includeIgnored)
            mutableState.update { it.copy(step = next, removing = false) }
        }
    }

    override fun onCleared() {
        dropStaging()
    }

    private fun saveAndCheck(
        uri: ArchiveUri,
        includeIgnored: Boolean,
    ): ArchiveToFileStep {
        val zip =
            runCatching { files.reserveExport() }.getOrElse { return failed(ArchiveProblem.Other) }
        staging = zip
        return try {
            copyAndCheck(zip, uri, exportAndVerify(zip, includeIgnored))
        } catch (stop: SaveStopped) {
            stop.problem?.let { failed(it) } ?: abandon()
        }
    }

    /** Writes the zip, then asks the core to check it. Throws [SaveStopped] when that fails. */
    private fun exportAndVerify(
        zip: TempFile,
        includeIgnored: Boolean,
    ): ArchiveVerify {
        exportZip(zip, includeIgnored)
        return runCatching { storage.verifyProjectArchive(projectId, zip.path, includeIgnored) }
            .getOrElse { throw SaveStopped(archiveProblemOf(it)) }
    }

    /** Writes the project into [zip]. Throws [SaveStopped] when the core refuses. */
    private fun exportZip(
        zip: TempFile,
        includeIgnored: Boolean,
    ) {
        val exported =
            runCatching { projects.export(projectId, zip.path, includeIgnored) }
                .getOrElse { throw SaveStopped(ArchiveProblem.Other) }
        if (exported is ArchiveResult.Failed) throw SaveStopped(ArchiveProblem.Other)
    }

    /**
     * Copies the zip to the chosen place, reads the copy back, and compares its hash. Throws
     * [SaveStopped] when a step fails or the person cancelled.
     */
    private fun copyAndCheck(
        zip: TempFile,
        uri: ArchiveUri,
        verify: ArchiveVerify,
    ): ArchiveToFileStep {
        checkNotCancelled()
        runCatching { files.copyOut(zip, uri) }
            .onFailure { throw SaveStopped(ArchiveProblem.Other) }
        if (savedCopyHash(uri) != verify.sha256) throw SaveStopped(ArchiveProblem.NotChecked)
        checkNotCancelled()
        return ArchiveToFileStep.Confirm(
            verify = verify,
            savedName = savedName(uri),
            savedBytes = savedBytes(uri, zip),
        )
    }

    private fun checkNotCancelled() {
        if (cancelRequested) throw SaveStopped(problem = null)
    }

    /** Copies the saved file back into a temp file, hashes it, and deletes the temp file. */
    private fun savedCopyHash(uri: ArchiveUri): String? {
        val copy = runCatching { files.copyIn(uri) }.getOrNull() ?: return null
        val hash = runCatching { hashFile(copy) }.getOrNull()
        files.delete(copy)
        return hash
    }

    private fun savedName(uri: ArchiveUri): String =
        runCatching { files.displayName(uri) }.getOrNull() ?: mutableState.value.suggestedName

    private fun savedBytes(
        uri: ArchiveUri,
        zip: TempFile,
    ): Long = runCatching { files.sizeBytes(uri) }.getOrNull() ?: fileBytes(zip.path)

    private fun removeFiles(
        zip: TempFile,
        confirm: ArchiveToFileStep.Confirm,
        includeIgnored: Boolean,
    ): ArchiveToFileStep {
        val freed =
            runCatching {
                storage.archiveProjectFiles(
                    projectId,
                    zip.path,
                    confirm.savedName,
                    includeIgnored,
                    clock(),
                )
            }
        dropStaging()
        return freed.fold(
            onSuccess = { ArchiveToFileStep.Done(it.bytesFreed) },
            onFailure = { ArchiveToFileStep.Failed(archiveProblemOf(it)) },
        )
    }

    /** Deletes the temp zip and forgets it. A missing file is not an error. */
    private fun dropStaging() {
        staging?.let { files.delete(it) }
        staging = null
    }

    private fun failed(problem: ArchiveProblem): ArchiveToFileStep {
        dropStaging()
        return ArchiveToFileStep.Failed(problem)
    }

    private fun abandon(): ArchiveToFileStep {
        dropStaging()
        return ArchiveToFileStep.Explain
    }
}

/** Ends a save early. A null [problem] means the person cancelled, which is not an error. */
private class SaveStopped(
    val problem: ArchiveProblem?,
) : Exception()
