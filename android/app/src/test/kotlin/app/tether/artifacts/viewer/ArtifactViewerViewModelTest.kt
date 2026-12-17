package app.tether.artifacts.viewer

import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.TextArtifactGateway
import app.tether.artifacts.TextAuthor
import app.tether.artifacts.TextSaveResult
import app.tether.artifacts.TextVersion
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ArtifactViewerViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeTextGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.viewer(): ArtifactViewerViewModel {
        val model = ArtifactViewerViewModel(gateway, ARTIFACT_ID, dispatcher)
        advanceUntilIdle()
        return model
    }

    @Test
    fun loads_the_newest_version_on_start() =
        runTest(dispatcher) {
            val state = viewer().state.value
            assertFalse(state.loading)
            assertEquals(1L, state.artifact?.version)
            assertEquals(1L, state.latestVersion)
            assertTrue(state.canEdit)
        }

    @Test
    fun refresh_replaces_the_shown_version_and_keeps_the_tab() =
        runTest(dispatcher) {
            val model = viewer()
            model.selectTab(ViewerTab.Source)
            gateway.addAgentVersion("second")
            model.refresh()
            advanceUntilIdle()
            val state = model.state.value
            assertEquals(2L, state.artifact?.version)
            assertEquals(2L, state.latestVersion)
            assertEquals(ViewerTab.Source, state.tab)
            assertFalse(state.newVersionAvailable)
        }

    @Test
    fun refresh_while_editing_only_flags_a_new_version_and_keeps_the_draft() =
        runTest(dispatcher) {
            val model = viewer()
            model.startEdit()
            model.onDraftChange("mine")
            gateway.addAgentVersion("second")
            model.refresh()
            advanceUntilIdle()
            val state = model.state.value
            assertTrue(state.newVersionAvailable)
            assertTrue(state.editing)
            assertEquals("mine", state.draft)
            assertEquals(1L, state.artifact?.version)
        }

    @Test
    fun edit_then_save_adds_a_version_and_leaves_edit_mode() =
        runTest(dispatcher) {
            val model = viewer()
            model.startEdit()
            model.onDraftChange("edited")
            model.save()
            advanceUntilIdle()
            val state = model.state.value
            assertEquals(2L, state.artifact?.version)
            assertEquals("edited", state.artifact?.text)
            assertEquals(2L, state.latestVersion)
            assertFalse(state.editing)
            assertEquals("", state.draft)
        }

    @Test
    fun save_conflict_keeps_the_draft_and_sets_the_conflict_banner() =
        runTest(dispatcher) {
            val model = viewer()
            gateway.conflictOnNextSave = true
            model.startEdit()
            model.onDraftChange("mine")
            model.save()
            advanceUntilIdle()
            val state = model.state.value
            assertTrue(state.conflict)
            assertTrue(state.editing)
            assertEquals("mine", state.draft)
            assertFalse(state.saving)
        }

    @Test
    fun reload_after_a_conflict_shows_the_latest_and_clears_the_draft() =
        runTest(dispatcher) {
            val model = viewer()
            gateway.conflictOnNextSave = true
            model.startEdit()
            model.onDraftChange("mine")
            model.save()
            advanceUntilIdle()
            model.reloadAfterConflict()
            advanceUntilIdle()
            val state = model.state.value
            assertEquals(2L, state.artifact?.version)
            assertEquals("agent edit", state.artifact?.text)
            assertFalse(state.conflict)
            assertFalse(state.editing)
            assertEquals("", state.draft)
        }

    @Test
    fun refused_save_keeps_the_draft_and_shows_the_message() =
        runTest(dispatcher) {
            val model = viewer()
            gateway.refuseWith = "The text is too large to save."
            model.startEdit()
            model.onDraftChange("long text")
            model.save()
            advanceUntilIdle()
            var state = model.state.value
            assertEquals("The text is too large to save.", state.refused)
            assertEquals("long text", state.draft)
            assertTrue(state.editing)
            model.clearRefused()
            state = model.state.value
            assertNull(state.refused)
        }

    @Test
    fun an_old_version_is_read_only_and_restore_adds_a_version() =
        runTest(dispatcher) {
            val model = viewer()
            model.startEdit()
            model.onDraftChange("second")
            model.save()
            advanceUntilIdle()
            model.showVersion(1L)
            advanceUntilIdle()
            var state = model.state.value
            assertEquals(1L, state.artifact?.version)
            assertEquals(2L, state.latestVersion)
            assertFalse(state.canEdit)
            model.startEdit()
            assertFalse(model.state.value.editing)

            model.restore(1L)
            advanceUntilIdle()
            state = model.state.value
            assertEquals(3L, state.artifact?.version)
            assertEquals("first", state.artifact?.text)
            assertEquals(3L, state.latestVersion)
            assertTrue(state.canEdit)
        }

    @Test
    fun versions_load_newest_first() =
        runTest(dispatcher) {
            val model = viewer()
            gateway.addAgentVersion("second")
            model.loadVersions()
            advanceUntilIdle()
            val numbers =
                model.state.value.versions
                    ?.map { it.number }
            assertEquals(listOf(2L, 1L), numbers)
        }

    @Test
    fun cancel_edit_drops_the_draft() =
        runTest(dispatcher) {
            val model = viewer()
            model.startEdit()
            model.onDraftChange("unwanted")
            model.cancelEdit()
            val state = model.state.value
            assertFalse(state.editing)
            assertEquals("", state.draft)
        }

    @Test
    fun a_thrown_error_sets_failed() =
        runTest(dispatcher) {
            gateway.failGet = true
            val state = viewer().state.value
            assertTrue(state.failed)
            assertFalse(state.loading)
            assertNull(state.artifact)
        }

    private companion object {
        const val ARTIFACT_ID = "a1"
    }
}

/** An in-memory gateway. Each save adds a version, as the Rust core does. */
private class FakeTextGateway : TextArtifactGateway {
    private val history = mutableListOf(textArtifact(1L, "first"))
    var conflictOnNextSave = false
    var refuseWith: String? = null
    var failGet = false

    /** Adds a version that an agent saved, the way the core does during a chat. */
    fun addAgentVersion(text: String) {
        history += textArtifact(history.last().version + 1, text)
    }

    override suspend fun create(
        title: String,
        format: ArtifactFormat,
        text: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): TextArtifact = textArtifact(1L, text)

    override suspend fun get(id: String): TextArtifact {
        check(!failGet) { "The gateway is down." }
        return history.last()
    }

    override suspend fun save(
        id: String,
        expectedVersion: Long,
        text: String,
    ): TextSaveResult {
        if (conflictOnNextSave) {
            conflictOnNextSave = false
            addAgentVersion("agent edit")
        }
        val refused = refuseWith
        return when {
            refused != null -> TextSaveResult.Refused(refused)
            expectedVersion != history.last().version -> TextSaveResult.Conflict(history.last())
            else -> {
                addAgentVersion(text)
                TextSaveResult.Saved(history.last())
            }
        }
    }

    override suspend fun versions(id: String): List<TextVersion> =
        history.map { TextVersion(it.version, TextAuthor.Agent, null, 0L, it.text.length.toLong()) }

    override suspend fun version(
        id: String,
        number: Long,
    ): TextArtifact = history.first { it.version == number }

    override suspend fun restore(
        id: String,
        number: Long,
        expectedVersion: Long,
    ): TextSaveResult {
        val body = version(id, number).text
        history += textArtifact(history.last().version + 1, body)
        return TextSaveResult.Saved(history.last())
    }

    override suspend fun exportBody(
        title: String,
        format: ArtifactFormat,
        text: String,
        extension: String,
    ): ByteArray = ByteArray(0)
}

private fun textArtifact(
    version: Long,
    text: String,
): TextArtifact =
    TextArtifact(
        id = "a1",
        title = "Notes",
        format = ArtifactFormat.Document,
        language = null,
        text = text,
        version = version,
        createdAtSeconds = 0L,
        updatedAtSeconds = 0L,
        sourceProjectId = null,
        sourceSessionId = "s1",
    )
