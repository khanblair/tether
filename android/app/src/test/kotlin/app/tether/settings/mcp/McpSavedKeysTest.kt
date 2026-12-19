package app.tether.settings.mcp

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Test

/** The saved key names that the detail screen lists. Names only, never values. */
@OptIn(ExperimentalCoroutinesApi::class)
class McpSavedKeysTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun the_detail_state_lists_header_variable_and_address_key_names() =
        runTest(dispatcher) {
            gateway.serverList +=
                sampleServer(id = "docs-search").copy(
                    url = "https://mcp.example.com/docs/\${TOKEN}",
                    headerNames = listOf("Authorization"),
                    envNames = listOf("API_KEY"),
                    urlSecretNames = listOf("TOKEN"),
                )
            val vm = McpServerDetailViewModel("docs-search", gateway, dispatcher)
            advanceUntilIdle()

            val keys =
                vm.state.value.server!!
                    .savedKeys()
            assertEquals(
                listOf(
                    McpSavedKey(McpKeyKind.Header, "Authorization"),
                    McpSavedKey(McpKeyKind.Environment, "API_KEY"),
                    McpSavedKey(McpKeyKind.UrlSecret, "TOKEN"),
                ),
                keys,
            )
        }

    @Test
    fun a_server_with_no_keys_lists_nothing() =
        runTest(dispatcher) {
            gateway.serverList += sampleServer(id = "plain").copy(headerNames = emptyList())
            val vm = McpServerDetailViewModel("plain", gateway, dispatcher)
            advanceUntilIdle()
            assertFalse(
                vm.state.value.server!!
                    .savedKeys()
                    .any(),
            )
        }

    @Test
    fun a_saved_key_row_holds_a_name_and_no_value() {
        val key = McpSavedKey(McpKeyKind.UrlSecret, "TOKEN")
        assertEquals("TOKEN", key.name)
        assertEquals(
            "McpUrlSecret(name=TOKEN, value=<hidden>)",
            McpUrlSecret("TOKEN", "secret-value").toString(),
        )
    }
}
