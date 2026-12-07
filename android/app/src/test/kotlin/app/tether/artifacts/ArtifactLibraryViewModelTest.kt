package app.tether.artifacts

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
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ArtifactLibraryViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private val ArtifactLibraryViewModel.current: ArtifactLibraryState
        get() = state.value

    private fun record(
        id: String,
        kind: ArtifactKind,
        title: String,
        updatedAtSeconds: Long,
    ) = ArtifactRecord(
        id = id,
        kind = kind,
        title = title,
        description = "",
        sourceProjectId = null,
        sourceSessionId = null,
        revision = 1L,
        createdAtSeconds = 0L,
        updatedAtSeconds = updatedAtSeconds,
        payloadJson = DocContent(listOf(DocBlock("paragraph", title))).toJson(),
    )

    private fun library(): FakeArtifactGateway =
        FakeArtifactGateway(
            mutableListOf(
                record("a", ArtifactKind.Docs, "Budget plan", 300L),
                record("b", ArtifactKind.Sheets, "apple tracker", 100L),
                record("c", ArtifactKind.Docs, "Zebra notes", 200L),
                record("d", ArtifactKind.Slides, "Launch deck", 50L),
            ),
            templateList =
                listOf(
                    ArtifactTemplate(
                        id = "t1",
                        version = 1,
                        kind = ArtifactKind.Docs,
                        title = "Weekly brief",
                        description = "status update",
                        payloadJson = DocContent(listOf(DocBlock("paragraph", "x"))).toJson(),
                    ),
                ),
        )

    @Test
    fun listsArtifactsAndTemplates() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(library())
            advanceUntilIdle()

            val state = model.current
            assertEquals(listOf("a", "b", "c", "d"), state.artifacts.map { it.id })
            assertEquals(listOf("t1"), state.templates.map { it.id })
            assertFalse(state.loading)
            assertFalse(state.failed)
        }

    @Test
    fun searchNarrowsTheList() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(library())
            advanceUntilIdle()

            model.setQuery("  PLAN ")
            advanceUntilIdle()

            assertEquals(listOf("a"), model.current.artifacts.map { it.id })
        }

    /** The four editor artifacts, plus two agent-made ones: a document and an image. */
    private fun libraryWithAgentArtifacts(): FakeArtifactGateway {
        val gateway = library()
        gateway.records += record("e", ArtifactKind.Text, "Trip notes", 400L)
        gateway.records += record("f", ArtifactKind.Text, "Logo", 350L)
        gateway.formats["e"] = ArtifactFormat.Document
        gateway.formats["f"] = ArtifactFormat.Image
        return gateway
    }

    @Test
    fun allFilterListsEveryArtifact() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(libraryWithAgentArtifacts())
            advanceUntilIdle()

            model.setFilter(LibraryFilter.All)
            advanceUntilIdle()

            assertEquals(LibraryFilter.All, model.current.filter)
            assertEquals(
                listOf("a", "b", "c", "d", "e", "f"),
                model.current.artifacts.map { it.id },
            )
        }

    @Test
    fun formatFilterShowsOnlyAgentArtifactsOfThatFormat() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(libraryWithAgentArtifacts())
            advanceUntilIdle()

            model.setFilter(LibraryFilter.Format(ArtifactFormat.Document))
            advanceUntilIdle()
            assertEquals(listOf("e"), model.current.artifacts.map { it.id })

            model.setFilter(LibraryFilter.Format(ArtifactFormat.Image))
            advanceUntilIdle()
            assertEquals(listOf("f"), model.current.artifacts.map { it.id })

            model.setFilter(LibraryFilter.Format(ArtifactFormat.Table))
            advanceUntilIdle()
            assertEquals(emptyList<String>(), model.current.artifacts.map { it.id })
        }

    @Test
    fun editorFilterHidesAgentArtifacts() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(libraryWithAgentArtifacts())
            advanceUntilIdle()

            model.setFilter(LibraryFilter.Editor)
            advanceUntilIdle()

            assertEquals(LibraryFilter.Editor, model.current.filter)
            assertEquals(listOf("a", "b", "c", "d"), model.current.artifacts.map { it.id })
        }

    @Test
    fun agentArtifactSummaryCarriesItsFormat() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(libraryWithAgentArtifacts())
            advanceUntilIdle()

            model.setFilter(LibraryFilter.All)
            advanceUntilIdle()

            val byId = model.current.artifacts.associateBy { it.id }
            assertEquals(ArtifactFormat.Document, byId.getValue("e").format)
            assertEquals(ArtifactFormat.Image, byId.getValue("f").format)
            assertEquals(null, byId.getValue("a").format)
        }

    @Test
    fun sortOrdersByRecentAndByTitle() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(library())
            advanceUntilIdle()
            val artifacts = model.current.artifacts

            assertEquals(
                listOf("a", "c", "b", "d"),
                sortArtifacts(artifacts, ArtifactSort.Recent).map { it.id },
            )
            assertEquals(
                listOf("b", "a", "d", "c"),
                sortArtifacts(artifacts, ArtifactSort.Title).map { it.id },
            )

            model.setSort(ArtifactSort.Title)
            assertEquals(ArtifactSort.Title, model.current.sort)
            model.setSort(ArtifactSort.Recent)
            assertEquals(ArtifactSort.Recent, model.current.sort)
        }

    @Test
    fun templateGalleryFiltersByKindAndQuery() {
        val templates = library().templateList
        val expenses =
            templates.single().copy(
                id = "t2",
                kind = ArtifactKind.Sheets,
                title = "Expense log",
                description = "monthly costs",
            )
        val all = templates + expenses

        assertEquals(listOf("t1"), filterTemplates(all, "", ArtifactKind.Docs).map { it.id })
        assertEquals(listOf("t2"), filterTemplates(all, "  COSTS ", null).map { it.id })
        val none = filterTemplates(all, "brief", ArtifactKind.Sheets)
        assertEquals(emptyList<ArtifactTemplate>(), none)
    }

    @Test
    fun renameSavesTheTrimmedTitleAndRefreshes() =
        runTest(dispatcher) {
            val gateway = library()
            val model = ArtifactLibraryViewModel(gateway)
            advanceUntilIdle()

            model.rename("a", "  Q3 plan  ")
            advanceUntilIdle()

            assertTrue(gateway.calls.contains("rename"))
            assertEquals("Q3 plan", gateway.records.first { it.id == "a" }.title)
            val renamed = model.current.artifacts.first { it.id == "a" }
            assertEquals("Q3 plan", renamed.title)
        }

    @Test
    fun renameIgnoresABlankTitle() =
        runTest(dispatcher) {
            val gateway = library()
            val model = ArtifactLibraryViewModel(gateway)
            advanceUntilIdle()

            model.rename("a", "   ")
            advanceUntilIdle()

            assertFalse(gateway.calls.contains("rename"))
            assertEquals("Budget plan", gateway.records.first { it.id == "a" }.title)
        }

    @Test
    fun duplicateCallsTheGatewayReportsTheNewIdAndRefreshes() =
        runTest(dispatcher) {
            val gateway = library()
            val model = ArtifactLibraryViewModel(gateway)
            advanceUntilIdle()
            var created: String? = null

            model.duplicate("a") { created = it }
            advanceUntilIdle()

            assertNotNull(created)
            assertTrue(gateway.calls.contains("duplicate"))
            assertEquals(5, model.current.artifacts.size)
            assertTrue(model.current.artifacts.any { it.id == created })
        }

    @Test
    fun deleteCallsTheGatewayAndRefreshes() =
        runTest(dispatcher) {
            val gateway = library()
            val model = ArtifactLibraryViewModel(gateway)
            advanceUntilIdle()

            model.delete("b")
            advanceUntilIdle()

            assertTrue(gateway.calls.contains("delete"))
            assertEquals(listOf("a", "c", "d"), model.current.artifacts.map { it.id })
            assertFalse(model.current.busy)
        }

    @Test
    fun gatewayErrorShowsTheErrorStateAndRetryWorks() =
        runTest(dispatcher) {
            val gateway = library()
            gateway.failure = IllegalStateException("offline")
            val model = ArtifactLibraryViewModel(gateway)
            advanceUntilIdle()

            assertTrue(model.current.failed)
            assertFalse(model.current.loading)
            assertTrue(model.current.artifacts.isEmpty())

            gateway.failure = null
            model.refresh()
            advanceUntilIdle()

            assertFalse(model.current.failed)
            assertFalse(model.current.loading)
            assertEquals(4, model.current.artifacts.size)
        }

    @Test
    fun emptyLibraryShowsTheEmptyState() =
        runTest(dispatcher) {
            val model = ArtifactLibraryViewModel(FakeArtifactGateway())
            advanceUntilIdle()

            val state = model.current
            assertTrue(state.artifacts.isEmpty())
            assertFalse(state.loading)
            assertFalse(state.failed)
        }
}
