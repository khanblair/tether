package app.tether.search.sources

import app.tether.R
import app.tether.search.SearchGroup
import app.tether.search.SearchRequest
import app.tether.search.SearchSource
import app.tether.search.SearchTarget
import app.tether.search.StringLookup
import app.tether.settings.mcp.McpApproval
import app.tether.settings.mcp.McpEnvironmentEntry
import app.tether.settings.mcp.McpGateway
import app.tether.settings.mcp.McpHeader
import app.tether.settings.mcp.McpImportPreview
import app.tether.settings.mcp.McpImportResult
import app.tether.settings.mcp.McpServer
import app.tether.settings.mcp.McpServerUpdate
import app.tether.settings.mcp.McpSignInStart
import app.tether.settings.mcp.McpStatus
import app.tether.settings.mcp.McpTool
import app.tether.settings.mcp.McpUrlSecret
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val OVER_LIMIT = 35
private const val LABEL_MCP = "MCP server"

class McpSearchSourceTest {
    private val lookup = StringLookup { id -> labels.getValue(id) }

    private fun source(gateway: McpGateway) =
        McpSearchSource(gateway, lookup) { serverId -> "settings/mcp/$serverId" }

    @Test
    fun nameMatchGivesAScreenResultWithTheUrlAsSnippet() =
        runTest {
            val gateway = ListingMcpGateway(listOf(server("s1", "Docs Search")))

            val result = source(gateway).search(SearchRequest("docs")).single()

            assertEquals("mcp:s1", result.key)
            assertEquals(SearchGroup.Settings, result.group)
            assertEquals("Docs Search", result.title)
            assertEquals(SearchTarget.Screen("settings/mcp/s1"), result.target)
            assertEquals("https://mcp.example.com/s1", result.snippet)
            assertEquals(LABEL_MCP, result.label)
        }

    @Test
    fun urlMatchFindsTheServer() =
        runTest {
            val gateway = ListingMcpGateway(listOf(server("s2", "Notes", url = "https://a.test/x")))

            val result = source(gateway).search(SearchRequest("a.test")).single()

            assertEquals("mcp:s2", result.key)
            assertEquals("https://a.test/x", result.snippet)
        }

    @Test
    fun toolMatchShowsTheToolNameAsSnippet() =
        runTest {
            val gateway =
                ListingMcpGateway(
                    listOf(server("s3", "Docs", tools = listOf("search_docs", "read_page"))),
                )

            val result = source(gateway).search(SearchRequest("read_page")).single()

            assertEquals("mcp:s3", result.key)
            assertEquals("read_page", result.snippet)
        }

    @Test
    fun stdioServerShowsItsCommandAsSnippet() =
        runTest {
            val stdio = server("s4", "Local", url = "", command = "npx docs-server")
            val gateway = ListingMcpGateway(listOf(stdio))

            val result = source(gateway).search(SearchRequest("npx")).single()

            assertEquals("npx docs-server", result.snippet)
        }

    @Test
    fun noMatchGivesNoResults() =
        runTest {
            val gateway = ListingMcpGateway(listOf(server("s1", "Docs")))

            assertTrue(source(gateway).search(SearchRequest("battery")).isEmpty())
        }

    @Test
    fun matchIgnoresLetterCase() =
        runTest {
            val gateway = ListingMcpGateway(listOf(server("s1", "Docs Search")))

            val results = source(gateway).search(SearchRequest("DOCS SEARCH"))

            assertEquals(listOf("mcp:s1"), results.map { it.key })
        }

    @Test
    fun nameMatchComesBeforeAUrlMatch() =
        runTest {
            val gateway =
                ListingMcpGateway(
                    listOf(
                        server("s1", "Other", url = "https://docs.test/a"),
                        server("s2", "Docs"),
                    ),
                )

            val keys = source(gateway).search(SearchRequest("docs")).map { it.key }

            assertEquals(listOf("mcp:s2", "mcp:s1"), keys)
        }

    @Test
    fun resultsAreLimitedToTheMaximum() =
        runTest {
            val servers = (1..OVER_LIMIT).map { server("s$it", "Docs $it") }

            val results = source(ListingMcpGateway(servers)).search(SearchRequest("docs"))

            assertEquals(SearchSource.MAX_PER_SOURCE, results.size)
        }

    @Test(expected = IllegalStateException::class)
    fun gatewayFailureIsPassedOn() =
        runTest {
            source(ListingMcpGateway(failure = IllegalStateException("core down")))
                .search(SearchRequest("docs"))
        }

    @Test
    fun snippetIsNullWhenTheServerHasNoEndpoint() =
        runTest {
            val bare = server("s5", "Docs", url = "")
            val gateway = ListingMcpGateway(listOf(bare))

            val result = source(gateway).search(SearchRequest("docs")).single()

            assertNull(result.snippet)
        }

    private fun server(
        id: String,
        name: String,
        url: String = "https://mcp.example.com/$id",
        command: String? = null,
        tools: List<String> = emptyList(),
    ): McpServer =
        McpServer(
            id = id,
            name = name,
            url = url,
            displayCommand = command,
            enabled = true,
            status = McpStatus.NotTried,
            headerNames = emptyList(),
            tools = tools.map { McpTool(it, "", true, McpApproval.Ask) },
        )

    companion object {
        private val labels = mapOf(R.string.search_extras_label_mcp_server to LABEL_MCP)
    }
}

/** A gateway that returns [list] from `servers()`, or throws [failure] when it is set. */
private class ListingMcpGateway(
    private val list: List<McpServer> = emptyList(),
    private val failure: Exception? = null,
) : McpGateway {
    override fun servers(): List<McpServer> {
        failure?.let { throw it }
        return list
    }

    override fun add(
        name: String,
        url: String,
        headers: List<McpHeader>,
        urlSecrets: List<McpUrlSecret>,
    ): String = error("not used")

    override fun update(update: McpServerUpdate) = error("not used")

    override fun addStdio(
        name: String,
        command: String,
        args: List<String>,
        environment: List<McpEnvironmentEntry>,
    ): String = error("not used")

    override fun signInBegin(
        serverId: String,
        clientId: String?,
        clientSecret: String?,
    ): McpSignInStart = error("not used")

    override fun signInWait(signInId: String) = error("not used")

    override fun signInCancel(signInId: String) = error("not used")

    override fun signOut(serverId: String) = error("not used")

    override fun remove(id: String) = error("not used")

    override fun setEnabled(
        id: String,
        enabled: Boolean,
    ) = error("not used")

    override fun setTool(
        serverId: String,
        tool: String,
        enabled: Boolean,
        approval: McpApproval,
    ) = error("not used")

    override fun refreshTools(
        id: String,
        confirmedCommand: String,
    ) = error("not used")

    override fun test(
        id: String,
        confirmedCommand: String,
    ): Int = error("not used")

    override fun previewConfig(text: String): McpImportPreview = error("not used")

    override fun importConfig(
        text: String,
        values: List<McpEnvironmentEntry>,
    ): List<McpImportResult> = error("not used")
}
