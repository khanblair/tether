package app.tether.search.sources

import app.tether.memory.AreaFailure
import app.tether.memory.AreaProblem
import app.tether.memory.FakeSkillsGateway
import app.tether.memory.SkillItem
import app.tether.memory.skill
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

class SkillSearchSourceTest {
    private val oauth = skill("oauth-helper", "Sets up OAuth for APIs")
    private val writer = skill("writer", "Writes short posts")

    @Test
    fun aNameMatchOpensTheSkillWithItsDescriptionAsSnippet() =
        runTest {
            val result = source(oauth, writer).search(SearchRequest("oauth-helper")).single()

            assertEquals("skill:oauth-helper", result.key)
            assertEquals(SearchGroup.Notes, result.group)
            assertEquals("oauth-helper", result.title)
            assertEquals(SearchTarget.Skill("oauth-helper"), result.target)
            assertEquals("Sets up OAuth for APIs", result.snippet)
            assertEquals("Skill", result.label)
        }

    @Test
    fun aDescriptionMatchFindsTheSkill() =
        runTest {
            val results = source(oauth, writer).search(SearchRequest("posts"))

            assertEquals(listOf("skill:writer"), results.map { it.key })
        }

    @Test
    fun matchingIgnoresCase() =
        runTest {
            val results = source(oauth, writer).search(SearchRequest("WRITES"))

            assertEquals(listOf("skill:writer"), results.map { it.key })
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            assertTrue(source(oauth, writer).search(SearchRequest("zebra")).isEmpty())
        }

    @Test
    fun anInvalidSkillIsListedByItsFolderWithNoSnippet() =
        runTest {
            val broken = SkillItem("broken-skill", "", "", false, "bad frontmatter")

            val result = source(broken).search(SearchRequest("broken")).single()

            assertEquals("broken-skill", result.title)
            assertNull(result.snippet)
        }

    @Test
    fun theLimitIsThirty() =
        runTest {
            val many = (1..40).map { skill("skill-$it", "Shared text") }

            val results = source(*many.toTypedArray()).search(SearchRequest("shared"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test
    fun aGatewayFailureIsRethrown() =
        runTest {
            val boom = AreaFailure(AreaProblem.Unavailable)
            val gateway = FakeSkillsGateway(items = listOf(oauth))
            gateway.failure = boom

            val failure =
                runCatching {
                    SkillSearchSource(gateway, "Skill").search(SearchRequest("oauth"))
                }.exceptionOrNull()

            assertSame(boom, failure)
        }

    private fun source(vararg items: SkillItem): SkillSearchSource =
        SkillSearchSource(FakeSkillsGateway(items = items.toList()), "Skill")
}
