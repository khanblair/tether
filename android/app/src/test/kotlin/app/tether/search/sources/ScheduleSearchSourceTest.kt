package app.tether.search.sources

import app.tether.schedules.FakeScheduleGateway
import app.tether.schedules.ScheduleTask
import app.tether.schedules.scheduleTask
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

class ScheduleSearchSourceTest {
    private val digest = task("digest", "Morning digest", "Summarize the inbox", enabled = true)
    private val report = task("report", "Weekly report", "Collect the metrics", enabled = false)

    @Test
    fun aTitleMatchOpensTheTaskWithNoSnippetAndNoLabelWhenOn() =
        runTest {
            val result = source(digest).search(SearchRequest("digest")).single()

            assertEquals("schedule:digest", result.key)
            assertEquals(SearchGroup.Schedules, result.group)
            assertEquals("Morning digest", result.title)
            assertEquals(SearchTarget.Schedule("digest"), result.target)
            assertNull(result.snippet)
            assertNull(result.label)
        }

    @Test
    fun aPromptMatchGivesTheSnippetAroundThePrompt() =
        runTest {
            val result = source(digest).search(SearchRequest("inbox")).single()

            assertEquals("Summarize the inbox", result.snippet)
        }

    @Test
    fun aTurnedOffTaskIsLabelledOff() =
        runTest {
            val result = source(report).search(SearchRequest("weekly")).single()

            assertEquals("Off", result.label)
        }

    @Test
    fun matchingIgnoresCase() =
        runTest {
            assertEquals(1, source(digest).search(SearchRequest("MORNING")).size)
            assertEquals(1, source(digest).search(SearchRequest("INBOX")).size)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            assertTrue(source(digest, report).search(SearchRequest("zebra")).isEmpty())
        }

    @Test
    fun theLimitIsThirty() =
        runTest {
            val many = (1..40).map { task("t$it", "Digest $it", "Prompt $it") }

            val results = source(*many.toTypedArray()).search(SearchRequest("digest"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test
    fun aGatewayFailureIsRethrown() =
        runTest {
            val boom = IllegalStateException("list failed")
            val gateway = FakeScheduleGateway(tasks = listOf(digest), failure = boom)

            val failure =
                runCatching {
                    ScheduleSearchSource(gateway, "Off").search(SearchRequest("digest"))
                }.exceptionOrNull()

            assertSame(boom, failure)
        }

    private fun source(vararg tasks: ScheduleTask): ScheduleSearchSource =
        ScheduleSearchSource(FakeScheduleGateway(tasks = tasks.toList()), "Off")

    private fun task(
        id: String,
        title: String,
        prompt: String,
        enabled: Boolean = true,
    ): ScheduleTask {
        val base = scheduleTask(id, title = title, enabled = enabled)
        return base.copy(draft = base.draft.copy(prompt = prompt))
    }
}
