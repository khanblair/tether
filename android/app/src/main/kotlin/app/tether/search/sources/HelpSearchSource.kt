package app.tether.search.sources

import app.tether.R
import app.tether.nav.HELP_ROUTE
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.search.matchesQuery
import app.tether.session.compose.CommandsGateway
import app.tether.session.compose.ComposerCommand
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Finds the slash commands the Help screen lists, by name and by description. A command whose
 * name matches comes first. The snippet is the command's description. A tap opens the Help
 * screen.
 */
class HelpSearchSource(
    private val commands: CommandsGateway,
    private val lookup: StringLookup,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Settings

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val all = withContext(Dispatchers.IO) { commands.commands() }
        val label = lookup.text(R.string.search_extras_label_help)
        return all
            .filter { matchesCommand(request.query, it) }
            .sortedBy { !matchesQuery(request.query, slashName(it)) }
            .map { toResult(it, label) }
            .distinctBy { it.key }
            .take(SearchSource.MAX_PER_SOURCE)
    }

    private fun matchesCommand(
        query: String,
        command: ComposerCommand,
    ): Boolean = matchesQuery(query, slashName(command), command.description)

    private fun slashName(command: ComposerCommand): String = "/" + command.name

    private fun toResult(
        command: ComposerCommand,
        label: String,
    ): SearchResult =
        SearchResult(
            key = "help:${command.name}",
            group = group,
            title = slashName(command),
            target = SearchTarget.Screen(HELP_ROUTE),
            snippet = command.description.takeIf { it.isNotBlank() },
            label = label,
        )
}
