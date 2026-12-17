package app.tether.search.sources

import app.tether.artifacts.ArtifactExportFormat
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactGateway
import app.tether.artifacts.ArtifactKind
import app.tether.artifacts.ArtifactRecord
import app.tether.artifacts.ArtifactSummary
import app.tether.artifacts.ArtifactTemplate
import app.tether.artifacts.TextArtifact
import app.tether.artifacts.TextArtifactGateway
import app.tether.artifacts.TextSaveResult
import app.tether.artifacts.TextVersion
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchTarget
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

private const val RESULT_CAP = 30

class ArtifactSearchSourceTest {
    private val document = ArtifactFormat.Document

    @Test
    fun aTitleMatchOfAnAgentMadeArtifactOpensTheViewerWithTheFormatLabel() =
        runTest {
            val source = source(rows = listOf(text("a1", "Trip plan", 10L, document)))

            val result = source.search(SearchRequest("trip")).single()

            assertEquals("artifact:a1", result.key)
            assertEquals("Trip plan", result.title)
            assertEquals(SearchTarget.Artifact("a1", agentMade = true), result.target)
            assertEquals("Document", result.label)
            assertEquals(SearchGroup.Artifacts, result.group)
            assertNull(result.snippet)
        }

    @Test
    fun aBodyMatchGivesASnippetFromTheBody() =
        runTest {
            val source =
                source(
                    rows = listOf(text("a1", "Notes", 10L, document)),
                    bodies = mapOf("a1" to "The budget for the trip is set."),
                )

            val result = source.search(SearchRequest("budget")).single()

            assertEquals("The budget for the trip is set.", result.snippet)
        }

    @Test
    fun aTitleMatchWithoutABodyMatchHasNoSnippet() =
        runTest {
            val source =
                source(
                    rows = listOf(text("a1", "Trip plan", 10L, document)),
                    bodies = mapOf("a1" to "Hotel booked for May."),
                )

            assertNull(source.search(SearchRequest("trip")).single().snippet)
        }

    @Test
    fun aBodyThatCannotLoadLeavesNoSnippetButKeepsTheResult() =
        runTest {
            val source = source(rows = listOf(text("a1", "Trip plan", 10L, document)))

            val results = source.search(SearchRequest("trip"))

            assertEquals(listOf("artifact:a1"), results.map { it.key })
            assertNull(results.single().snippet)
        }

    @Test
    fun anOldArtifactGivesItsKindAsLabelAndIsNotAgentMade() =
        runTest {
            val old = ArtifactSummary("d1", ArtifactKind.Docs, "Budget doc", 1L, 5L)
            val source = source(rows = listOf(old))

            val result = source.search(SearchRequest("budget")).single()

            assertEquals("artifact:d1", result.key)
            assertEquals(SearchTarget.Artifact("d1", agentMade = false), result.target)
            assertEquals("Docs", result.label)
            assertNull(result.snippet)
        }

    @Test
    fun noRowsGiveNoResults() =
        runTest {
            val source = source(rows = emptyList())

            assertTrue(source.search(SearchRequest("trip")).isEmpty())
        }

    @Test
    fun resultsAreNewestFirstAndCappedAt30() =
        runTest {
            val rows = (1..40).map { text("a$it", "Trip $it", it.toLong(), document) }
            val source = source(rows = rows)

            val results = source.search(SearchRequest("trip"))

            assertEquals(RESULT_CAP, results.size)
            assertEquals("artifact:a40", results.first().key)
            assertEquals("artifact:a11", results.last().key)
        }

    @Test
    fun matchingIgnoresLetterCase() =
        runTest {
            val source =
                source(
                    rows = listOf(text("a1", "Trip plan", 10L, document)),
                    bodies = mapOf("a1" to "Book the TRIP hotel"),
                )

            val result = source.search(SearchRequest("TRIP")).single()

            assertEquals("Book the TRIP hotel", result.snippet)
        }

    @Test
    fun aFailingListPropagatesTheException() =
        runTest {
            val boom = IllegalStateException("list failed")
            val source = source(rows = emptyList(), failure = boom)

            val failure = runCatching { source.search(SearchRequest("trip")) }.exceptionOrNull()

            assertSame(boom, failure)
        }

    private fun source(
        rows: List<ArtifactSummary>,
        bodies: Map<String, String> = emptyMap(),
        failure: Exception? = null,
    ) = ArtifactSearchSource(
        artifacts = StubArtifacts(rows, failure),
        bodies = StubBodies(bodies),
        formatLabel = { it.name },
        kindLabel = { it.name },
    )

    private fun text(
        id: String,
        title: String,
        updatedAt: Long,
        format: ArtifactFormat,
    ) = ArtifactSummary(
        id = id,
        kind = ArtifactKind.Text,
        title = title,
        revision = 1L,
        updatedAtSeconds = updatedAt,
        format = format,
    )
}

/** An artifact gateway that returns the rows it was given, as the core returns matches. */
private class StubArtifacts(
    private val rows: List<ArtifactSummary>,
    private val failure: Exception?,
) : ArtifactGateway {
    override suspend fun list(
        query: String?,
        kind: ArtifactKind?,
    ): List<ArtifactSummary> {
        failure?.let { throw it }
        return rows
    }

    override suspend fun get(id: String): ArtifactRecord = unused()

    override suspend fun create(
        kind: ArtifactKind,
        title: String,
        payloadJson: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): ArtifactRecord = unused()

    override suspend fun save(
        id: String,
        expectedRevision: Long,
        title: String,
        payloadJson: String,
    ): ArtifactRecord = unused()

    override suspend fun duplicate(id: String): ArtifactRecord = unused()

    override suspend fun rename(
        id: String,
        title: String,
    ): Unit = unused()

    override suspend fun delete(id: String): Unit = unused()

    override suspend fun templates(): List<ArtifactTemplate> = unused()

    override suspend fun createFromTemplate(templateId: String): ArtifactRecord = unused()

    override suspend fun export(
        id: String,
        format: ArtifactExportFormat,
        sheetIndex: Int?,
    ): ByteArray = unused()

    override suspend fun evaluateSheet(
        id: String,
        sheetIndex: Int,
    ): String = unused()

    override suspend fun filterData(
        id: String,
        query: String,
        limit: Int,
    ): String = unused()

    private fun unused(): Nothing = error("not used by this test")
}

/** A text gateway that returns the body given for each id. An id with no body throws. */
private class StubBodies(
    private val bodies: Map<String, String>,
) : TextArtifactGateway {
    override suspend fun create(
        title: String,
        format: ArtifactFormat,
        text: String,
        sourceProjectId: String?,
        sourceSessionId: String?,
    ): TextArtifact = unused()

    override suspend fun get(id: String): TextArtifact {
        val body = bodies[id] ?: error("no body for $id")
        return TextArtifact(
            id = id,
            title = "",
            format = ArtifactFormat.Document,
            language = null,
            text = body,
            version = 1L,
            createdAtSeconds = 0L,
            updatedAtSeconds = 0L,
            sourceProjectId = null,
            sourceSessionId = null,
        )
    }

    override suspend fun save(
        id: String,
        expectedVersion: Long,
        text: String,
    ): TextSaveResult = unused()

    override suspend fun versions(id: String): List<TextVersion> = unused()

    override suspend fun version(
        id: String,
        number: Long,
    ): TextArtifact = unused()

    override suspend fun restore(
        id: String,
        number: Long,
        expectedVersion: Long,
    ): TextSaveResult = unused()

    override suspend fun exportBody(
        title: String,
        format: ArtifactFormat,
        text: String,
        extension: String,
    ): ByteArray = unused()

    private fun unused(): Nothing = error("not used by this test")
}
