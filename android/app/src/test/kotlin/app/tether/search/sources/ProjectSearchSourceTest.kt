package app.tether.search.sources

import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.storage.FakeStorageGateway
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ProjectSearchSourceTest {
    private fun project(
        id: String,
        name: String,
        archivedName: String? = null,
    ) = ProjectStorage(
        projectId = id,
        name = name,
        filesBytes = 0L,
        sessionCount = 0L,
        historyBytes = 0L,
        inPrivateStorage = true,
        archivedName = archivedName,
    )

    private fun source(storage: FakeStorageGateway) = ProjectSearchSource(storage, "Archived")

    @Test
    fun nameMatchGivesAProjectResultWithoutLabel() =
        runTest {
            val storage = FakeStorageGateway(projects = listOf(project("p1", "Battery Tool")))

            val result = source(storage).search(SearchRequest("battery")).single()

            assertEquals("project:p1", result.key)
            assertEquals(SearchGroup.Projects, result.group)
            assertEquals("Battery Tool", result.title)
            assertEquals(SearchTarget.Project("p1"), result.target)
            assertNull(result.label)
            assertNull(result.snippet)
        }

    @Test
    fun archivedProjectHasTheArchivedLabel() =
        runTest {
            val storage =
                FakeStorageGateway(
                    projects = listOf(project("p2", "Battery Old", archivedName = "old.zip")),
                )

            val result = source(storage).search(SearchRequest("battery")).single()

            assertEquals("Archived", result.label)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val storage = FakeStorageGateway(projects = listOf(project("p1", "Notes")))

            assertTrue(source(storage).search(SearchRequest("battery")).isEmpty())
        }

    @Test
    fun matchIgnoresLetterCase() =
        runTest {
            val storage = FakeStorageGateway(projects = listOf(project("p1", "battery TOOL")))

            val results = source(storage).search(SearchRequest("BATTERY"))

            assertEquals(listOf("project:p1"), results.map { it.key })
        }

    @Test
    fun projectScopeReturnsNothing() =
        runTest {
            val storage = FakeStorageGateway(projects = listOf(project("p1", "Battery Tool")))

            val results = source(storage).search(SearchRequest("battery", projectId = "p1"))

            assertTrue(results.isEmpty())
            assertTrue(storage.calls.isEmpty())
        }

    @Test
    fun resultsAreLimitedToThirty() =
        runTest {
            val storage =
                FakeStorageGateway(
                    projects = (1..35).map { project("p$it", "Battery $it") },
                )

            assertEquals(
                SearchSource.MAX_PER_SOURCE,
                source(storage).search(SearchRequest("battery")).size,
            )
        }

    @Test(expected = StorageFailureException::class)
    fun gatewayFailurePropagates() =
        runTest {
            val storage = FakeStorageGateway(failure = StorageFailure.NotFound)

            source(storage).search(SearchRequest("battery"))
        }
}
