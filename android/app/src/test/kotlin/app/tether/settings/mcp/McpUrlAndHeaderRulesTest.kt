package app.tether.settings.mcp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** URL placeholders, the reserved header names, and the environment limit. */
class McpUrlAndHeaderRulesTest {
    private val placeholder = "\${"

    @Test
    fun url_secret_names_are_distinct_and_in_order_of_appearance() {
        val url = "https://a.test/${placeholder}B}/${placeholder}A}?x=${placeholder}B}"
        assertEquals(listOf("B", "A"), urlSecretNames(url))
    }

    @Test
    fun a_placeholder_is_valid_in_the_path_or_the_query() {
        assertTrue(isValidServerUrl("https://mcp.example.com/docs/${placeholder}TOKEN}"))
        assertTrue(isValidServerUrl("https://mcp.example.com/mcp?key=${placeholder}TOKEN}"))
    }

    @Test
    fun a_placeholder_in_the_host_is_refused() {
        assertFalse(isValidServerUrl("https://${placeholder}HOST}/docs"))
        assertFalse(isValidServerUrl("https://mcp.${placeholder}HOST}.example.com/docs"))
    }

    @Test
    fun a_stray_placeholder_marker_is_refused() {
        assertFalse(isValidServerUrl("https://mcp.example.com/$placeholder"))
        assertFalse(isValidServerUrl("https://mcp.example.com/${placeholder}1BAD}"))
    }

    @Test
    fun a_placeholder_name_is_at_most_64_characters() {
        val longest = "a".repeat(64)
        val tooLong = "a".repeat(65)
        assertTrue(isValidServerUrl("https://mcp.example.com/${placeholder}$longest}"))
        assertFalse(isValidServerUrl("https://mcp.example.com/${placeholder}$tooLong}"))
    }

    @Test
    fun at_most_8_distinct_placeholders_are_allowed() {
        val eight = (1..8).joinToString("/") { "${placeholder}K$it}" }
        val nine = (1..9).joinToString("/") { "${placeholder}K$it}" }
        assertTrue(isValidServerUrl("https://mcp.example.com/$eight"))
        assertFalse(isValidServerUrl("https://mcp.example.com/$nine"))
    }

    @Test
    fun a_repeated_placeholder_counts_once() {
        val nine = (1..8).joinToString("/") { "${placeholder}K$it}" }
        assertTrue(isValidServerUrl("https://mcp.example.com/$nine/${placeholder}K1}"))
    }

    @Test
    fun plain_http_is_still_refused_with_a_placeholder() {
        assertFalse(isValidServerUrl("http://mcp.example.com/${placeholder}TOKEN}"))
    }

    @Test
    fun reserved_header_names_are_refused_in_any_case() {
        val reserved =
            listOf(
                "Host",
                "Content-Length",
                "Transfer-Encoding",
                "Connection",
                "Accept",
                "Content-Type",
                "Mcp-Session-Id",
                "MCP-PROTOCOL-VERSION",
            )
        reserved.forEach { name ->
            assertFalse(name, isValidHeaderName(name))
            assertFalse(name.lowercase(), isValidHeaderName(name.lowercase()))
        }
        assertTrue(isValidHeaderName("X-Team"))
        assertTrue(isValidHeaderName("Authorization"))
    }

    @Test
    fun the_environment_limit_is_16() {
        assertEquals(16, MCP_MAX_ENVIRONMENT_ENTRIES)
        val fifteen = AddStdioMcpServerUiState(environment = List(15) { StdioEnvironmentDraft() })
        val sixteen = AddStdioMcpServerUiState(environment = List(16) { StdioEnvironmentDraft() })
        assertTrue(fifteen.canAddEnvironment)
        assertFalse(sixteen.canAddEnvironment)
    }
}
