package app.tether.artifacts

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ArtifactEditorViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private val ArtifactEditorViewModel.current: ArtifactEditorState
        get() = state.value

    private fun paragraph(text: String): DocContent =
        DocContent(listOf(DocBlock("paragraph", text)))

    private fun docRecord(content: ArtifactContent): ArtifactRecord =
        ArtifactRecord(
            id = "doc-1",
            kind = ArtifactKind.Docs,
            title = "Notes",
            description = "",
            sourceProjectId = null,
            sourceSessionId = null,
            revision = 1L,
            createdAtSeconds = 0L,
            updatedAtSeconds = 0L,
            payloadJson = content.toJson(),
        )

    private fun gateway(): FakeArtifactGateway =
        FakeArtifactGateway(mutableListOf(docRecord(paragraph("A"))))

    @Test
    fun loadsTheRecordAndItsContentAsClean() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            val state = model.current
            assertFalse(state.loading)
            assertEquals("Notes", state.title)
            assertEquals(paragraph("A"), state.content)
            assertEquals(paragraph("A"), state.savedContent)
            assertFalse(state.dirty)
        }

    @Test
    fun editUndoAndRedoRestoreTheRightContent() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            model.edit(paragraph("B"))
            model.edit(paragraph("C"))
            assertEquals(paragraph("C"), model.current.content)
            assertEquals(2, model.current.undo.size)
            assertTrue(model.current.redo.isEmpty())

            model.undo()
            assertEquals(paragraph("B"), model.current.content)
            assertEquals(1, model.current.redo.size)
            model.undo()
            assertEquals(paragraph("A"), model.current.content)
            assertTrue(model.current.undo.isEmpty())

            model.redo()
            assertEquals(paragraph("B"), model.current.content)
            model.redo()
            assertEquals(paragraph("C"), model.current.content)
            assertTrue(model.current.redo.isEmpty())
        }

    @Test
    fun aNewEditAfterUndoClearsRedo() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            model.edit(paragraph("B"))
            model.undo()
            assertEquals(1, model.current.redo.size)

            model.edit(paragraph("D"))
            assertEquals(paragraph("D"), model.current.content)
            assertTrue(model.current.redo.isEmpty())
        }

    @Test
    fun undoStackKeepsOnlyTheLastFiftyEdits() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            for (i in 1..60) {
                model.edit(paragraph("v$i"))
            }
            assertEquals(50, model.current.undo.size)

            repeat(50) { model.undo() }
            assertEquals(paragraph("v10"), model.current.content)
            assertTrue(model.current.undo.isEmpty())

            model.undo()
            assertEquals(paragraph("v10"), model.current.content)
        }

    @Test
    fun editingToTheSameContentIsIgnored() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            model.edit(paragraph("A"))

            assertTrue(model.current.undo.isEmpty())
            assertFalse(model.current.dirty)
        }

    @Test
    fun saveMovesFromSavingToSavedAndRunsTheCallback() =
        runTest(dispatcher) {
            val gateway = gateway()
            gateway.saveGate = CompletableDeferred()
            val model = ArtifactEditorViewModel(gateway, "doc-1")
            advanceUntilIdle()
            model.setTitle("Renamed")
            model.edit(paragraph("B"))
            var saved = false

            model.save { saved = true }
            advanceUntilIdle()
            assertTrue(model.current.saving)
            assertFalse(saved)

            gateway.saveGate?.complete(Unit)
            advanceUntilIdle()

            val state = model.current
            assertFalse(state.saving)
            assertFalse(state.saveFailed)
            assertFalse(state.dirty)
            assertEquals(2L, state.record?.revision)
            assertEquals(paragraph("B"), state.savedContent)
            assertTrue(saved)
        }

    @Test
    fun saveFailureKeepsTheChangesAndShowsSaveFailed() =
        runTest(dispatcher) {
            val gateway = gateway()
            gateway.saveFailure = IllegalStateException("disk full")
            val model = ArtifactEditorViewModel(gateway, "doc-1")
            advanceUntilIdle()
            model.setTitle("Renamed")

            model.save()
            advanceUntilIdle()

            val state = model.current
            assertFalse(state.saving)
            assertTrue(state.saveFailed)
            assertFalse(state.conflict)
            assertTrue(state.dirty)
            assertEquals(1L, state.record?.revision)
        }

    @Test
    fun saveConflictSetsTheConflictFlag() =
        runTest(dispatcher) {
            val gateway = gateway()
            gateway.saveFailure = IllegalStateException("Revision Conflict")
            val model = ArtifactEditorViewModel(gateway, "doc-1")
            advanceUntilIdle()
            model.setTitle("Renamed")

            model.save()
            advanceUntilIdle()

            assertTrue(model.current.saveFailed)
            assertTrue(model.current.conflict)
        }

    @Test
    fun unsavedChangesAreDirtyUntilSaved() =
        runTest(dispatcher) {
            val model = ArtifactEditorViewModel(gateway(), "doc-1")
            advanceUntilIdle()

            model.setTitle("Renamed")
            assertTrue(model.current.dirty)

            model.setTitle("Notes")
            model.edit(paragraph("B"))
            assertTrue(model.current.dirty)

            model.save()
            advanceUntilIdle()
            assertFalse(model.current.dirty)
        }

    @Test
    fun savingACleanEditorRunsTheCallbackWithoutCallingTheGateway() =
        runTest(dispatcher) {
            val gateway = gateway()
            val model = ArtifactEditorViewModel(gateway, "doc-1")
            advanceUntilIdle()
            var saved = false

            model.save { saved = true }
            advanceUntilIdle()

            assertTrue(saved)
            assertFalse(gateway.calls.contains("save"))
        }
}
