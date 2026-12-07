package app.tether.search.sources

import app.tether.R
import app.tether.nav.HELP_ROUTE
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.session.compose.CommandResolution
import app.tether.session.compose.CommandsGateway
import app.tether.session.compose.ComposerCommand
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val OVER_LIMIT = 35
private const val LABEL_HELP = "Help"

class HelpSearchSourceTest {
    private val lookup = StringLookup { id -> labels.getValue(id) }

    private fun source(commands: CommandsGateway) = HelpSearchSource(commands, lookup)

    @Test
    fun nameMatchGivesAHelpResult() =
        runTest {
            val gateway = FakeCommands(command("compact", "Summarize the context now"))

            val result = source(gateway).search(SearchRequest("compact")).single()

            assertEquals("help:compact", result.key)
            assertEquals(SearchGroup.Settings, result.group)
            assertEquals("/compact", result.title)
            assertEquals(SearchTarget.Screen(HELP_ROUTE), result.target)
            assertEquals("Summarize the context now", result.snippet)
            assertEquals(LABEL_HELP, result.label)
        }

    @Test
    fun descriptionMatchFindsTheCommand() =
        runTest {
            val gateway = FakeCommands(command("compact", "Summarize the context now"))

            val results = source(gateway).search(SearchRequest("summarize"))

            assertEquals(listOf("help:compact"), results.map { it.key })
        }

    @Test
    fun slashPrefixedQueryMatchesTheName() =
        runTest {
            val gateway = FakeCommands(command("clear", "Empty the chat"))

            val results = source(gateway).search(SearchRequest("/clear"))

            assertEquals(listOf("help:clear"), results.map { it.key })
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val gateway = FakeCommands(command("compact", "Summarize the context now"))

            assertTrue(source(gateway).search(SearchRequest("battery")).isEmpty())
        }

    @Test
    fun matchIgnoresLetterCase() =
        runTest {
            val gateway = FakeCommands(command("compact", "Summarize the context now"))

            val results = source(gateway).search(SearchRequest("COMPACT"))

            assertEquals(listOf("help:compact"), results.map { it.key })
        }

    @Test
    fun nameMatchComesBeforeADescriptionMatch() =
        runTest {
            val gateway =
                FakeCommands(
                    command("usage", "Clear context usage"),
                    command("clear", "Empty the chat"),
                )

            val keys = source(gateway).search(SearchRequest("clear")).map { it.key }

            assertEquals(listOf("help:clear", "help:usage"), keys)
        }

    @Test
    fun resultsAreLimitedToTheMaximum() =
        runTest {
            val many = (1..OVER_LIMIT).map { command("cmd$it", "Helper $it") }

            val gateway = FakeCommands(*many.toTypedArray())

            val results = source(gateway).search(SearchRequest("helper"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test(expected = IllegalStateException::class)
    fun gatewayFailureIsPassedOn() =
        runTest {
            source(FakeCommands(failure = IllegalStateException("runtime down")))
                .search(SearchRequest("compact"))
        }

    private fun command(
        name: String,
        description: String,
    ) = ComposerCommand(name, description, null, true, null)

    companion object {
        private val labels = mapOf(R.string.search_extras_label_help to LABEL_HELP)
    }
}

/** A command list that returns [commands], or throws [failure] when it is set. */
private class FakeCommands(
    vararg commands: ComposerCommand,
    private val failure: Exception? = null,
) : CommandsGateway {
    private val list = commands.toList()

    override fun commands(): List<ComposerCommand> {
        failure?.let { throw it }
        return list
    }

    override fun resolve(input: String): CommandResolution = error("not used")
}
