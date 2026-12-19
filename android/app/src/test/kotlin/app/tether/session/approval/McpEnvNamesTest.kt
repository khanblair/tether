package app.tether.session.approval

import org.junit.Assert.assertEquals
import org.junit.Test

class McpEnvNamesTest {
    @Test
    fun a_local_server_lists_one_name_per_secret_token_before_the_command() {
        assertEquals(
            listOf("API_KEY", "REGION"),
            mcpEnvNames("mcp_add_server", "API_KEY=<secret> REGION=<secret> npx -y @acme/server"),
        )
    }

    @Test
    fun a_web_address_and_a_command_without_names_list_nothing() {
        assertEquals(emptyList<String>(), mcpEnvNames("mcp_add_server", "https://mcp.example.test"))
        assertEquals(emptyList<String>(), mcpEnvNames("mcp_add_server", "npx -y @acme/server"))
    }

    @Test
    fun a_secret_mark_after_the_command_is_not_a_name() {
        assertEquals(
            listOf("TOKEN"),
            mcpEnvNames("mcp_add_server", "TOKEN=<secret> node server.js OTHER=<secret>"),
        )
    }

    @Test
    fun a_token_that_is_not_a_valid_name_is_left_out() {
        assertEquals(
            listOf("GOOD"),
            mcpEnvNames("mcp_add_server", "GOOD=<secret> 1BAD=<secret> -x=<secret> node"),
        )
    }

    @Test
    fun another_tool_never_lists_names() {
        assertEquals(emptyList<String>(), mcpEnvNames("run", "TOKEN=<secret> node server.js"))
    }
}
