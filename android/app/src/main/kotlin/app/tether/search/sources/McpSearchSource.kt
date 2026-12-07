package app.tether.search.sources

import app.tether.R
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchResult
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.search.matchesQuery
import app.tether.settings.mcp.McpGateway
import app.tether.settings.mcp.McpServer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Finds the MCP servers the person saved, by name, URL or command, and by the names of their
 * tools. It reads only the saved list, so it never connects to a server. A server whose name
 * matches comes first. The snippet is the server's command or URL, or the name of a matching tool.
 * A tap opens the server's detail screen.
 *
 * [serverRoute] builds the route of one server's detail screen from its id.
 */
class McpSearchSource(
    private val gateway: McpGateway,
    private val lookup: StringLookup,
    private val serverRoute: (serverId: String) -> String,
) : SearchSource {
    override val group: SearchGroup = SearchGroup.Settings

    override suspend fun search(request: SearchRequest): List<SearchResult> {
        val servers = withContext(Dispatchers.IO) { gateway.servers() }
        val label = lookup.text(R.string.search_extras_label_mcp_server)
        return servers
            .filter { matchesServer(request.query, it) }
            .sortedBy { !matchesQuery(request.query, it.name) }
            .map { server -> toResult(server, request.query, label) }
            .take(SearchSource.MAX_PER_SOURCE)
    }

    private fun matchesServer(
        query: String,
        server: McpServer,
    ): Boolean {
        val toolNames = server.tools.joinToString(" ") { it.name }
        return matchesQuery(query, server.name, server.url, server.displayCommand, toolNames)
    }

    private fun toResult(
        server: McpServer,
        query: String,
        label: String,
    ): SearchResult =
        SearchResult(
            key = "mcp:${server.id}",
            group = group,
            title = server.name,
            target = SearchTarget.Screen(serverRoute(server.id)),
            snippet = snippetFor(server, query),
            label = label,
        )

    private fun snippetFor(
        server: McpServer,
        query: String,
    ): String? {
        val endpoint =
            listOfNotNull(server.displayCommand, server.url).firstOrNull { it.isNotBlank() }
        val toolHit = server.tools.firstOrNull { matchesQuery(query, it.name) }?.name
        val matchedByTool =
            toolHit != null &&
                !matchesQuery(query, server.name, server.url, server.displayCommand)
        return if (matchedByTool) toolHit else endpoint
    }
}
