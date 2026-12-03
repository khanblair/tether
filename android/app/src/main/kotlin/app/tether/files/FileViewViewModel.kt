package app.tether.files

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.core.generated.HighlightSpanView
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * What the file viewer shows. [preview] is the core's read of the file, and [lines] are its text
 * split into lines. [problem] is set when the read failed. [syntax] holds the colored spans by
 * one-based line number. [syntaxOff] is true for a file too large to color.
 */
@Immutable
data class FileViewUiState(
    val loading: Boolean = true,
    val preview: FilePreview? = null,
    val lines: List<String> = emptyList(),
    val problem: FilesProblem? = null,
    val syntax: Map<Int, List<HighlightSpanView>> = emptyMap(),
    val syntaxOff: Boolean = false,
)

/**
 * State holder for one file. The read and the highlight run on [io]; [retry] reads the file again.
 * The highlight of the last text is kept, so a read of the same text does not run it again.
 */
class FileViewViewModel(
    private val projectId: String,
    private val path: String,
    private val files: FilesGateway,
    private val highlighter: HighlightGateway = CoreHighlightGateway(),
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(FileViewUiState())
    private var cache: Pair<String, Map<Int, List<HighlightSpanView>>>? = null

    /** The viewer state. */
    val state: StateFlow<FileViewUiState> = mutableState.asStateFlow()

    init {
        retry()
    }

    /** Reads the file again. The last text stays out of view while the read runs. */
    fun retry() {
        mutableState.value = FileViewUiState(loading = true)
        viewModelScope.launch {
            val result = callCore(io) { files.readFile(projectId, path) }
            val loaded =
                result.fold(
                    onSuccess = { preview ->
                        FileViewUiState(
                            loading = false,
                            preview = preview,
                            lines = preview.text?.let(::sourceLines).orEmpty(),
                        )
                    },
                    onFailure = {
                        FileViewUiState(loading = false, problem = it.filesProblem())
                    },
                )
            mutableState.value = loaded
            addSyntax(loaded.preview?.text)
        }
    }

    /** Colors [text] when it is small enough; a large file gets the notice instead. */
    private suspend fun addSyntax(text: String?) {
        if (text == null) return
        if (isTooLargeForSyntax(text)) {
            mutableState.update { it.copy(syntaxOff = true) }
            return
        }
        val spans = syntaxFor(text)
        mutableState.update { it.copy(syntax = spans) }
    }

    /** The spans of [text], from the cache when it is the text already highlighted. */
    private suspend fun syntaxFor(text: String): Map<Int, List<HighlightSpanView>> {
        cache?.takeIf { it.first == text }?.let { return it.second }
        val lines = callCore(io) { highlighter.highlight(path, text) }.getOrNull().orEmpty()
        val spans = lines.associate { it.line.toInt() to it.spans }
        cache = text to spans
        return spans
    }

    companion object {
        /** Builds the viewer model for the file at [path] in the project with [projectId]. */
        fun factory(
            projectId: String,
            path: String,
            files: FilesGateway,
        ) = viewModelFactory {
            initializer { FileViewViewModel(projectId, path, files) }
        }
    }
}
