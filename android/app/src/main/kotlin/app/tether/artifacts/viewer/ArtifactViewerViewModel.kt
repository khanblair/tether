package app.tether.artifacts.viewer

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.TextArtifactGateway
import app.tether.artifacts.TextSaveResult
import app.tether.artifacts.TextVersion
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.coroutines.cancellation.CancellationException

/**
 * What the viewer shows for one artifact. [artifact] is the version on screen. [latestVersion] is
 * the newest version known, which only a refresh or a save moves. [draft] holds the text being
 * edited, and it is kept when a save is refused or conflicts.
 */
data class ViewerState(
    val loading: Boolean = true,
    val artifact: TextArtifact? = null,
    val latestVersion: Long = 0,
    val tab: ViewerTab = ViewerTab.Preview,
    val editing: Boolean = false,
    val draft: String = "",
    val saving: Boolean = false,
    val versions: List<TextVersion>? = null,
    val newVersionAvailable: Boolean = false,
    val conflict: Boolean = false,
    val refused: String? = null,
    val failed: Boolean = false,
)

/** The two tabs of the viewer. Preview draws the artifact, and Source shows its text. */
enum class ViewerTab { Preview, Source }

/**
 * True when the shown version is the newest one. An old version is read only, so the person
 * cannot edit it.
 */
val ViewerState.canEdit: Boolean
    get() = artifact != null && artifact.version == latestVersion

/**
 * Loads one text artifact for the viewer and runs its edits. Saves check the version that was
 * edited, so a version saved meanwhile shows as a conflict and the draft is kept. Call every
 * gateway method on [io].
 */
class ArtifactViewerViewModel(
    private val gateway: TextArtifactGateway,
    private val id: String,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutable = MutableStateFlow(ViewerState())

    /** The viewer state. The screen collects it. */
    val state: StateFlow<ViewerState> = mutable.asStateFlow()

    init {
        refresh()
    }

    /**
     * Loads the newest version. When the viewer is not editing, a newer version replaces the one
     * on screen and the tab stays put. When it is editing, the newer version only sets
     * [ViewerState.newVersionAvailable], so the draft is never replaced.
     */
    fun refresh() {
        call {
            val fetched = withContext(io) { gateway.get(id) }
            mutable.update { applyFetched(it, fetched) }
        }
    }

    /** Shows [tab]. */
    fun selectTab(tab: ViewerTab) {
        mutable.update { it.copy(tab = tab) }
    }

    /** Starts editing the shown version, if it is the newest. The draft starts as its text. */
    fun startEdit() {
        mutable.update { current ->
            val shown = current.artifact
            if (!current.canEdit || current.editing || shown == null) {
                current
            } else {
                current.copy(
                    editing = true,
                    draft = shown.text,
                    tab = ViewerTab.Source,
                    refused = null,
                    failed = false,
                )
            }
        }
    }

    /** Keeps the text the person types. It is ignored when the viewer is not editing. */
    fun onDraftChange(text: String) {
        mutable.update { if (it.editing) it.copy(draft = text) else it }
    }

    /** Leaves edit mode and drops the draft. */
    fun cancelEdit() {
        mutable.update { it.copy(editing = false, draft = "", conflict = false, refused = null) }
    }

    /**
     * Saves the draft as the next version, checked against the version that was edited. A
     * conflict or a refusal keeps the draft and sets a banner.
     */
    fun save() {
        val current = mutable.value
        val shown = current.artifact ?: return
        if (!current.canEdit || !current.editing || current.saving) return
        mutable.update { it.copy(saving = true, conflict = false, refused = null, failed = false) }
        val text = current.draft
        call {
            val result = withContext(io) { gateway.save(id, shown.version, text) }
            mutable.update { applyResult(it, result) }
        }
    }

    /** Loads the newest version and drops the draft. Used after a conflict or a new version. */
    fun reloadAfterConflict() {
        call {
            val latest = withContext(io) { gateway.get(id) }
            mutable.update {
                it.copy(
                    loading = false,
                    failed = false,
                    artifact = latest,
                    latestVersion = latest.version,
                    editing = false,
                    draft = "",
                    conflict = false,
                    newVersionAvailable = false,
                    refused = null,
                )
            }
        }
    }

    /** Loads the saved versions, newest first, into [ViewerState.versions]. */
    fun loadVersions() {
        call {
            val list = withContext(io) { gateway.versions(id) }
            val newestFirst = list.sortedByDescending { version -> version.number }
            mutable.update { it.copy(versions = newestFirst) }
        }
    }

    /**
     * Shows the saved version [number] read only. [ViewerState.latestVersion] does not change. It
     * does nothing while the viewer is editing, so a draft is never lost.
     */
    fun showVersion(number: Long) {
        if (mutable.value.editing) return
        call {
            val version = withContext(io) { gateway.version(id, number) }
            mutable.update { it.copy(failed = false, artifact = version) }
        }
    }

    /**
     * Saves the body of version [number] as a new version. It is checked against the newest
     * version, and it does nothing while the viewer is editing.
     */
    fun restore(number: Long) {
        val current = mutable.value
        if (current.editing || current.saving) return
        mutable.update { it.copy(saving = true, refused = null, failed = false) }
        call {
            val result = withContext(io) { gateway.restore(id, number, current.latestVersion) }
            mutable.update { applyResult(it, result) }
        }
    }

    /** Clears the refusal banner. */
    fun clearRefused() {
        mutable.update { it.copy(refused = null) }
    }

    /** Builds the viewer for the artifact [id]. */
    companion object {
        fun factory(
            gateway: TextArtifactGateway,
            id: String,
        ): ViewModelProvider.Factory =
            viewModelFactory {
                initializer { ArtifactViewerViewModel(gateway, id) }
            }
    }

    /**
     * Runs [block] on the model scope. A failure, other than a cancellation, sets
     * [ViewerState.failed].
     */
    @Suppress("TooGenericExceptionCaught")
    private fun call(block: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                block()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                mutable.update { it.copy(loading = false, saving = false, failed = true) }
            }
        }
    }
}

/**
 * Applies a fetched newest version to [current], following the rules of
 * [ArtifactViewerViewModel.refresh].
 */
private fun applyFetched(
    current: ViewerState,
    fetched: TextArtifact,
): ViewerState =
    when {
        current.artifact == null ->
            current.copy(
                loading = false,
                failed = false,
                artifact = fetched,
                latestVersion = fetched.version,
            )
        fetched.version <= current.latestVersion -> current.copy(loading = false, failed = false)
        current.editing -> current.copy(loading = false, failed = false, newVersionAvailable = true)
        else ->
            current.copy(
                loading = false,
                failed = false,
                artifact = fetched,
                latestVersion = fetched.version,
                newVersionAvailable = false,
            )
    }

/**
 * Applies the outcome of a save or a restore. A conflict while editing keeps the draft. A conflict
 * from a restore shows the newest version, because there is no draft to keep.
 */
private fun applyResult(
    current: ViewerState,
    result: TextSaveResult,
): ViewerState =
    when (result) {
        is TextSaveResult.Saved ->
            current.copy(
                saving = false,
                artifact = result.artifact,
                latestVersion = result.artifact.version,
                editing = false,
                draft = "",
                conflict = false,
                refused = null,
                newVersionAvailable = false,
            )
        is TextSaveResult.Conflict ->
            if (current.editing) {
                current.copy(saving = false, conflict = true)
            } else {
                current.copy(
                    saving = false,
                    artifact = result.latest,
                    latestVersion = result.latest.version,
                )
            }
        is TextSaveResult.Refused -> current.copy(saving = false, refused = result.message)
    }
