package app.tether.search.sources

import app.tether.home.FakeProjectGateway
import app.tether.home.ProjectInfo
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.session.FakeSessionGateway
import app.tether.session.FakeSessionSettingsGateway
import app.tether.session.SearchHit
import app.tether.session.sessionInfo
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SessionSearchSourceTest {
    private val labels =
        SessionSearchSource.Labels(
            archived = "Archived",
            chat = "Chat",
            archivedChat = "Archived, Chat",
        )
    private val projects =
        FakeProjectGateway(
            listOf(
                ProjectInfo("p1", "Battery Tool", lastActivityMs = 1L),
                ProjectInfo("p2", "Notes", lastActivityMs = 2L),
            ),
        )
    private val sessions = FakeSessionGateway()
    private val transcripts = FakeSessionSettingsGateway()
    private val source = SessionSearchSource(projects, sessions, transcripts, labels)

    private suspend fun search(
        query: String,
        projectId: String? = null,
    ): List<SearchResult> = source.search(SearchRequest(query, projectId))

    @Test
    fun titleMatchIsFoundWithTheProjectNameAsLabel() =
        runTest {
            sessions.sessionsByProject["p1"] = listOf(sessionInfo("s1", title = "Fix the battery"))

            val result = search("battery").single()

            assertEquals("session:s1", result.key)
            assertEquals(SearchGroup.Sessions, result.group)
            assertEquals("Fix the battery", result.title)
            assertEquals(SearchTarget.Session("s1"), result.target)
            assertEquals("Battery Tool", result.label)
            assertNull(result.snippet)
        }

    @Test
    fun projectNameMatchFindsItsSessions() =
        runTest {
            sessions.sessionsByProject["p2"] = listOf(sessionInfo("s2", title = "Plan"))

            assertEquals(listOf("session:s2"), search("notes").map { it.key })
        }

    @Test
    fun messageMatchGivesSnippetAndChatLabel() =
        runTest {
            sessions.chats = listOf(sessionInfo("c1", title = "Login help", isChat = true))
            transcripts.transcriptHits =
                listOf(SearchHit("c1", "Login help", "The battery drains at night"))

            val result = search("batt").single()

            assertEquals("session:c1", result.key)
            assertEquals("Login help", result.title)
            assertEquals("The battery drains at night", result.snippet)
            assertEquals(SearchTarget.Session("c1"), result.target)
            assertEquals("Chat", result.label)
            assertTrue(transcripts.calls.contains("searchTranscripts:batt:60"))
        }

    @Test
    fun sessionFoundByTitleAndMessageShowsOnceWithTheMessageSnippet() =
        runTest {
            sessions.sessionsByProject["p1"] = listOf(sessionInfo("s1", title = "Battery plan"))
            transcripts.transcriptHits =
                listOf(SearchHit("s1", "Battery plan", "We ran a battery test today"))

            val results = search("battery")

            assertEquals(listOf("session:s1"), results.map { it.key })
            assertEquals("We ran a battery test today", results.single().snippet)
        }

    @Test
    fun titleMatchesComeFirstNewestFirstThenMessageMatches() =
        runTest {
            sessions.sessionsByProject["p1"] =
                listOf(
                    sessionInfo("old", title = "Battery old", updatedAtMs = 10L),
                    sessionInfo("new", title = "Battery new", updatedAtMs = 20L),
                )
            transcripts.transcriptHits = listOf(SearchHit("m1", "Other", "battery in a message"))

            assertEquals(
                listOf("session:new", "session:old", "session:m1"),
                search("battery").map { it.key },
            )
        }

    @Test
    fun messageMatchesCollapseToOneResultPerSession() =
        runTest {
            transcripts.transcriptHits =
                listOf(
                    SearchHit("m1", "Other", "battery a"),
                    SearchHit("m1", "Other", "battery b"),
                )

            val results = search("battery")

            assertEquals(1, results.size)
            assertEquals("battery a", results.single().snippet)
        }

    @Test
    fun archivedSessionAndArchivedChatHaveArchivedLabels() =
        runTest {
            sessions.archivedByProject["p1"] = listOf(sessionInfo("a1", title = "Old battery"))
            sessions.archivedChats =
                listOf(sessionInfo("a2", title = "Old battery chat", isChat = true))

            val byKey = search("battery").associateBy { it.key }

            assertEquals("Archived", byKey.getValue("session:a1").label)
            assertEquals("Archived, Chat", byKey.getValue("session:a2").label)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            sessions.sessionsByProject["p1"] = listOf(sessionInfo("s1", title = "Fix login"))

            assertTrue(search("invoice").isEmpty())
        }

    @Test
    fun matchIgnoresLetterCase() =
        runTest {
            sessions.sessionsByProject["p1"] = listOf(sessionInfo("s1", title = "Fix the BATTERY"))

            assertEquals(listOf("session:s1"), search("Battery").map { it.key })
        }

    @Test
    fun resultsAreLimitedToThirtyTitleMatches() =
        runTest {
            sessions.sessionsByProject["p1"] =
                (1..35).map {
                    sessionInfo("s$it", title = "Battery $it", updatedAtMs = it.toLong())
                }

            assertEquals(SearchSource.MAX_PER_SOURCE, search("battery").size)
        }

    @Test
    fun resultsAreLimitedToThirtyMessageMatches() =
        runTest {
            transcripts.transcriptHits = (1..40).map { SearchHit("m$it", "Other", "battery $it") }

            assertEquals(SearchSource.MAX_PER_SOURCE, search("battery").size)
        }

    @Test(expected = IllegalStateException::class)
    fun gatewayFailurePropagates() =
        runTest {
            transcripts.failNext = IllegalStateException("core down")

            search("battery")
        }

    @Test
    fun projectScopeSearchesOnlyThatProject() =
        runTest {
            sessions.sessionsByProject["p1"] =
                listOf(sessionInfo("s9", title = "Battery elsewhere"))
            transcripts.sessionHits = listOf(SearchHit("s1", "Fix the battery", "Fix the battery"))

            val results = search("battery", projectId = "p1")

            assertEquals(listOf("session:s1"), results.map { it.key })
            assertEquals("Battery Tool", results.single().label)
            assertEquals(listOf("searchSessions:p1:battery"), transcripts.calls)
        }

    @Test
    fun projectScopePutsTitleMatchesFirstAndKeepsMessageOnlyHits() =
        runTest {
            transcripts.sessionHits =
                listOf(
                    SearchHit("m1", "Login", "Login"),
                    SearchHit("s1", "Battery plan", "Battery plan"),
                )

            val results = search("battery", projectId = "p1")

            assertEquals(listOf("session:s1", "session:m1"), results.map { it.key })
            assertNull(results[1].snippet)
        }
}
