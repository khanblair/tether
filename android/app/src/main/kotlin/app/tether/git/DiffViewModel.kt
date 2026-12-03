package app.tether.git

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.core.generated.HunkInput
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
 * State holder for the diff screen. [path] limits the diff to one file, or is null for all
 * changes. Switching the staged side reads the diff again for that side. A newer read cancels an
 * older one still running.
 */
class DiffViewModel(
    private val projectId: String,
    private val path: String?,
    initialStaged: Boolean,
    private val gateway: GitGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(DiffUiState(path = path, staged = initialStaged))

    /** The screen state. */
    val state: StateFlow<DiffUiState> = mutableState.asStateFlow()

    private var loadJob: Job? = null

    init {
        load()
    }

    /** The user picked a side. Picking the side already shown does nothing. */
    fun setStaged(staged: Boolean) {
        if (staged == mutableState.value.staged) return
        mutableState.update { it.copy(staged = staged, notice = null) }
        load()
    }

    /** The user marked a hunk Keep. This only changes the view state. */
    fun keepHunk(key: HunkKey) {
        mutableState.update { it.copy(reviewed = it.reviewed + key) }
    }

    /**
     * Reverts one hunk in the working tree. The other hunks stay as they are. On success the
     * diff is read again; on failure the notice says why. A hunk that cannot be read does nothing.
     */
    fun undoHunk(key: HunkKey) {
        val (file, input) = hunkTarget(key) ?: return
        viewModelScope.launch {
            val outcome = callCore(io) { gateway.undoHunk(projectId, file.path, input) }
            outcome.fold(
                onSuccess = {
                    mutableState.update {
                        it.copy(notice = DiffNotice.HunkUndone, reviewed = it.reviewed - key)
                    }
                    load()
                },
                onFailure = { failure ->
                    mutableState.update { it.copy(notice = failure.undoNotice()) }
                },
            )
        }
    }

    /** The user turned line wrapping on or off. No read is needed. */
    fun toggleWrap() {
        mutableState.update { it.copy(wrap = !it.wrap) }
    }

    /** Reads the diff again. Also used by Try again after a failure. */
    fun retry() {
        mutableState.update { it.copy(notice = null) }
        load()
    }

    /** The file and the core input of the hunk named by [key], once the diff has loaded. */
    private fun hunkTarget(key: HunkKey): Pair<DiffFile, HunkInput>? {
        val files = (mutableState.value.content as? Loadable.Ready)?.value?.files.orEmpty()
        val file = files.getOrNull(key.fileIndex)
        val input = file?.hunks?.getOrNull(key.hunkIndex)?.toHunkInput()
        return if (file != null && input != null) file to input else null
    }

    private fun load() {
        val request = DiffRequest(staged = mutableState.value.staged, path = path)
        mutableState.update { it.copy(content = Loadable.Loading) }
        loadJob?.cancel()
        loadJob =
            viewModelScope.launch {
                val outcome = callCore(io) { readDiff(request) }
                val result: Loadable<DiffContent> =
                    outcome.fold(
                        onSuccess = { Loadable.Ready(it) },
                        onFailure = { Loadable.Failed(it.gitFailure()) },
                    )
                mutableState.update { it.copy(content = result) }
            }
    }

    private fun Throwable.undoNotice(): DiffNotice =
        if (this is HunkUndoException && problem == HunkUndoProblem.FileChanged) {
            DiffNotice.FileChanged
        } else {
            DiffNotice.UndoFailed
        }

    private fun readDiff(request: DiffRequest): DiffContent {
        val text = gateway.diff(projectId, request)
        return DiffContent(
            files = UnifiedDiffParser.parse(text),
            truncated = UnifiedDiffParser.isTruncated(text),
        )
    }
}
