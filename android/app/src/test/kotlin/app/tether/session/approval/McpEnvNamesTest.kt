package app.tether.session.approval

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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

    @Test
    fun the_old_single_line_format_gives_environment_variable_slots() {
        assertEquals(
            listOf(McpSecretSlot("API_KEY", ENVIRONMENT_DETAIL)),
            mcpSecretSlots("mcp_add_server", "API_KEY=<secret> npx -y @acme/server"),
        )
    }

    @Test
    fun an_http_add_gives_one_slot_per_secret_line_with_its_detail() {
        val target =
            "https://mcp.example.test/mcp?key=\${API_KEY}\n" +
                "secret API_KEY | in the URL as \${API_KEY}\n" +
                "secret Authorization | header, sent as: Bearer <secret>"
        assertEquals(
            listOf(
                McpSecretSlot("API_KEY", "in the URL as \${API_KEY}"),
                McpSecretSlot("Authorization", "header, sent as: Bearer <secret>"),
            ),
            mcpSecretSlots("mcp_add_server", target),
        )
        assertEquals(listOf("API_KEY", "Authorization"), mcpEnvNames("mcp_add_server", target))
    }

    @Test
    fun a_header_name_with_hyphens_is_a_valid_slot_name() {
        assertEquals(
            listOf("X-API-Key"),
            mcpEnvNames(
                "mcp_add_server",
                "https://mcp.example.test/mcp\nsecret X-API-Key | header, sent as: <secret>",
            ),
        )
    }

    @Test
    fun an_update_with_one_slot_lists_that_slot() {
        val target = "update docs: address unchanged\nsecret TOKEN | environment variable"
        assertEquals(
            listOf(McpSecretSlot("TOKEN", ENVIRONMENT_DETAIL)),
            mcpSecretSlots("mcp_update_server", target),
        )
    }

    @Test
    fun an_update_with_no_slot_lines_lists_nothing() {
        assertEquals(
            emptyList<McpSecretSlot>(),
            mcpSecretSlots("mcp_update_server", "update docs: https://new.example.test/mcp"),
        )
    }

    @Test
    fun a_slot_name_that_fails_the_rule_is_dropped() {
        val long = "A".repeat(129)
        assertEquals(
            listOf("GOOD"),
            mcpEnvNames(
                "mcp_add_server",
                "https://mcp.example.test\n" +
                    "secret bad name | header, sent as: <secret>\n" +
                    "secret $long | header, sent as: <secret>\n" +
                    "secret GOOD | header, sent as: <secret>",
            ),
        )
    }

    @Test
    fun a_repeated_slot_name_is_kept_once_in_order() {
        assertEquals(
            listOf("TOKEN", "OTHER"),
            mcpEnvNames(
                "mcp_update_server",
                "update docs: address unchanged\n" +
                    "secret TOKEN | environment variable\n" +
                    "secret OTHER | environment variable\n" +
                    "secret TOKEN | header, sent as: <secret>",
            ),
        )
    }

    @Test
    fun a_secret_line_for_another_tool_lists_nothing() {
        assertEquals(
            emptyList<String>(),
            mcpEnvNames("run", "https://x.test\nsecret TOKEN | environment variable"),
        )
    }

    @Test
    fun a_command_that_starts_with_the_word_secret_is_not_a_slot() {
        assertEquals(emptyList<String>(), mcpEnvNames("mcp_add_server", "secret-tool run"))
    }

    @Test
    fun the_host_of_an_https_address_with_port_and_path_is_lower_case() {
        assertEquals(
            "mcp.example.test",
            mcpTargetHost("https://MCP.Example.test:8443/mcp?x=1#top\nsecret A | header"),
        )
    }

    @Test
    fun the_host_of_an_update_line_is_its_address() {
        assertEquals(
            "api.example.test",
            mcpTargetHost("update docs: https://api.example.test/v1\nsecret A | header"),
        )
    }

    @Test
    fun a_plain_http_address_gives_its_host() {
        assertEquals("localhost", mcpTargetHost("http://localhost:3000"))
    }

    @Test
    fun a_target_with_no_address_has_no_host() {
        assertNull(mcpTargetHost("npx -y @acme/server"))
        assertNull(mcpTargetHost("update docs: address unchanged"))
    }

    @Test
    fun an_address_only_on_a_later_line_is_not_the_host() {
        assertNull(mcpTargetHost("npx -y @acme/server\nhttps://a.example.test/mcp"))
    }
}
