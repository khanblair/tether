package app.tether.artifacts

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class ArtifactEditorState(
    val loading: Boolean = true,
    val failed: Boolean = false,
    val record: ArtifactRecord? = null,
    val title: String = "",
    val content: ArtifactContent? = null,
    val savedContent: ArtifactContent? = null,
    val saving: Boolean = false,
    val saveFailed: Boolean = false,
    val conflict: Boolean = false,
    val exportFailed: Boolean = false,
    val readMode: Boolean = false,
    val undo: List<ArtifactContent> = emptyList(),
    val redo: List<ArtifactContent> = emptyList(),
) {
    val dirty: Boolean get() = record != null && (title != record.title || content != savedContent)
}

/** One editable artifact with local undo/redo and revision-checked saves. */
class ArtifactEditorViewModel(
    private val gateway: ArtifactGateway,
    private val id: String,
) : ViewModel() {
    private val mutable = MutableStateFlow(ArtifactEditorState())
    val state = mutable.asStateFlow()

    init {
        reload()
    }

    fun reload() {
        viewModelScope.launch {
            mutable.update {
                it.copy(
                    loading = true,
                    failed = false,
                    saveFailed = false,
                    conflict = false,
                )
            }
            runCatching { gateway.get(id) }
                .mapCatching { record -> record to ArtifactContent.fromJson(record.payloadJson) }
                .onSuccess { (record, content) ->
                    mutable.value =
                        ArtifactEditorState(
                            loading = false,
                            record = record,
                            title = record.title,
                            content = content,
                            savedContent = content,
                        )
                }.onFailure { mutable.update { it.copy(loading = false, failed = true) } }
        }
    }

    fun setTitle(title: String) = mutable.update { it.copy(title = title) }

    fun setReadMode(readMode: Boolean) = mutable.update { it.copy(readMode = readMode) }

    fun edit(content: ArtifactContent) {
        mutable.update { current ->
            val previous = current.content ?: return@update current
            if (previous == content) {
                current
            } else {
                current.copy(
                    content = content,
                    undo = (current.undo + previous).takeLast(MAX_UNDO),
                    redo = emptyList(),
                    saveFailed = false,
                )
            }
        }
    }

    fun undo() {
        mutable.update { current ->
            val previous = current.undo.lastOrNull() ?: return@update current
            current.copy(
                content = previous,
                undo = current.undo.dropLast(1),
                redo = current.content?.let { current.redo + it }.orEmpty(),
            )
        }
    }

    fun redo() {
        mutable.update { current ->
            val next = current.redo.lastOrNull() ?: return@update current
            current.copy(
                content = next,
                redo = current.redo.dropLast(1),
                undo = current.content?.let { current.undo + it }.orEmpty(),
            )
        }
    }

    fun save(onSaved: () -> Unit = {}) {
        val snapshot = mutable.value
        val record = snapshot.record
        val content = snapshot.content
        val blocked = snapshot.title.isBlank() || snapshot.saving
        if (record == null || content == null || blocked) return
        if (!snapshot.dirty) {
            onSaved()
            return
        }
        viewModelScope.launch {
            mutable.update { it.copy(saving = true, saveFailed = false, conflict = false) }
            runCatching {
                gateway.save(
                    id,
                    record.revision,
                    snapshot.title.trim(),
                    content.toJson(),
                )
            }.onSuccess { saved ->
                mutable.update {
                    it.copy(
                        record = saved,
                        savedContent = content,
                        saving = false,
                    )
                }
                onSaved()
            }.onFailure { error ->
                mutable.update {
                    it.copy(
                        saving = false,
                        saveFailed = true,
                        conflict =
                            error.message?.contains("conflict", ignoreCase = true) == true,
                    )
                }
            }
        }
    }

    fun export(
        format: ArtifactExportFormat,
        sheetIndex: Int? = null,
        onReady: (ByteArray) -> Unit,
    ) {
        viewModelScope.launch {
            runCatching { gateway.export(id, format, sheetIndex) }
                .onSuccess(onReady)
                .onFailure { mutable.update { it.copy(exportFailed = true) } }
        }
    }

    fun markExportFailed() = mutable.update { it.copy(exportFailed = true) }

    companion object {
        private const val MAX_UNDO = 50
    }
}
