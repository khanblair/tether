package app.tether.search.sources

import app.tether.memory.AreaFailure
import app.tether.memory.AreaProblem
import app.tether.memory.FakeMemoryGateway
import app.tether.memory.FakeVaultGateway
import app.tether.memory.MemoryFile
import app.tether.memory.note
import app.tether.nav.MEMORY_ROUTE
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class NoteSearchSourceTest {
    private val labels =
        NoteSearchLabels(memory = "Memory", agentFile = "MEMORY.md", userFile = "USER.md")

    @Test
    fun aVaultTitleMatchOpensTheNoteWithNoLabel() =
        runTest {
            val vault = FakeVaultGateway()
            vault.notes["notes/oauth.md"] = note("notes/oauth.md", "Some body text.")
            val results = source(vault = vault).search(SearchRequest("oauth"))

            assertEquals(1, results.size)
            val result = results.single()
            assertEquals("note:notes/oauth.md", result.key)
            assertEquals(SearchGroup.Notes, result.group)
            assertEquals("oauth", result.title)
            assertEquals(SearchTarget.Note("notes/oauth.md"), result.target)
            assertNull(result.label)
        }

    @Test
    fun aSnippetComesFromTheBodyAfterTheFrontmatter() =
        runTest {
            val vault = FakeVaultGateway()
            vault.notes["notes/oauth.md"] =
                note(
                    "notes/oauth.md",
                    "---\ntitle: OAuth\n---\nThe OAuth token is kept on the device.",
                )
            val result = source(vault = vault).search(SearchRequest("oauth")).single()

            assertTrue(result.snippet.orEmpty().startsWith("The OAuth token"))
        }

    @Test
    fun aMemoryFileMatchedByItsTextOpensTheMemoryScreen() =
        runTest {
            val text = "Likes tea.\n§\nUses Kampala time"
            val memory = FakeMemoryGateway(mapOf(MemoryFile.User to text))
            val results = source(memory = memory).search(SearchRequest("kampala"))

            val result = results.single()
            assertEquals("memory:User", result.key)
            assertEquals("USER.md", result.title)
            assertEquals(SearchTarget.Screen(MEMORY_ROUTE), result.target)
            assertEquals("Memory", result.label)
            assertEquals("Uses Kampala time", result.snippet)
        }

    @Test
    fun aMemoryFileMatchesIgnoringCase() =
        runTest {
            val memory = FakeMemoryGateway(mapOf(MemoryFile.Memory to "Prefers SHORT answers"))

            assertEquals(1, source(memory = memory).search(SearchRequest("short")).size)
            assertEquals(1, source(memory = memory).search(SearchRequest("SHORT")).size)
        }

    @Test
    fun aVaultMatchIgnoresCaseInTheTitle() =
        runTest {
            val vault = FakeVaultGateway()
            vault.notes["notes/plan.md"] = note("notes/plan.md", "body")

            assertEquals(1, source(vault = vault).search(SearchRequest("PLAN")).size)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val vault = FakeVaultGateway()
            vault.notes["notes/plan.md"] = note("notes/plan.md", "body")
            val memory = FakeMemoryGateway(mapOf(MemoryFile.Memory to "Prefers short answers"))

            assertTrue(source(vault, memory).search(SearchRequest("zebra")).isEmpty())
        }

    @Test
    fun memoryResultsComeFirstAndTheVaultFillsTheRestOfTheLimit() =
        runTest {
            val vault = FakeVaultGateway()
            repeat(40) { vault.notes["plan-$it.md"] = note("plan-$it.md", "body") }
            val memory = FakeMemoryGateway(mapOf(MemoryFile.Memory to "A plan for the week"))

            val results = source(vault, memory).search(SearchRequest("plan"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
            assertEquals("memory:Memory", results.first().key)
        }

    @Test
    fun theLimitIsThirtyWhenNoMemoryFileMatches() =
        runTest {
            val vault = FakeVaultGateway()
            repeat(40) { vault.notes["plan-$it.md"] = note("plan-$it.md", "body") }

            val results = source(vault = vault).search(SearchRequest("plan"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
            assertTrue(results.all { it.key.startsWith("note:") })
        }

    @Test
    fun aVaultFailureIsRethrown() =
        runTest {
            val vault = FakeVaultGateway()
            val boom = AreaFailure(AreaProblem.Unavailable)
            vault.failure = boom

            val failure =
                runCatching {
                    source(vault = vault).search(SearchRequest("plan"))
                }.exceptionOrNull()

            assertSame(boom, failure)
        }

    private fun source(
        vault: FakeVaultGateway = FakeVaultGateway(),
        memory: FakeMemoryGateway = FakeMemoryGateway(),
    ): NoteSearchSource = NoteSearchSource(vault, memory, labels)
}
