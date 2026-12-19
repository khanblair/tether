package app.tether.settings.mcp

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** The edit form of a stdio server. It keeps the transport and never runs the command on save. */
@OptIn(ExperimentalCoroutinesApi::class)
class AddStdioMcpServerEditTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.editModel(server: McpServer = savedServer()): AddStdioMcpServerViewModel {
        val vm = AddStdioMcpServerViewModel(gateway, dispatcher, editing = server)
        advanceUntilIdle()
        return vm
    }

    @Test
    fun edit_prefills_command_arguments_and_one_row_per_saved_variable() =
        runTest(dispatcher) {
            val vm = editModel()
            val state = vm.state.value
            assertTrue(state.editing)
            assertEquals("docs-search", state.name)
            assertEquals("npx", state.command)
            assertEquals("-y\nserver-docs", state.arguments)
            assertEquals(listOf("API_KEY"), state.environment.map { it.name })
            assertTrue(state.canAdd)
        }

    @Test
    fun save_keeps_a_blank_saved_variable_and_never_adds_a_second_server() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.add()
            advanceUntilIdle()

            val update = gateway.updateRequests.single()
            assertEquals("npx", update.command)
            assertEquals(listOf("-y", "server-docs"), update.args)
            assertNull(update.url)
            assertEquals(listOf("API_KEY" to null), update.env!!.map { it.name to it.value })
            assertEquals(emptyList<McpSecretUpdate>(), update.headers)
            assertEquals(emptyList<McpSecretUpdate>(), update.urlSecrets)
            assertTrue(gateway.addStdioRequests.isEmpty())
            assertFalse(gateway.calls.any { it.startsWith("test") })
            assertEquals("docs-search", vm.state.value.addedId)
        }

    @Test
    fun a_new_variable_name_needs_a_value() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.addEnvironment()
            vm.onEnvironmentNameChange(1, "NEW_KEY")
            assertFalse(vm.state.value.canAdd)
            vm.onEnvironmentValueChange(1, "new-value")
            assertTrue(vm.state.value.canAdd)
        }

    @Test
    fun a_typed_variable_value_is_sent_and_the_others_are_kept() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.onEnvironmentValueChange(0, "typed-value")
            vm.add()
            advanceUntilIdle()
            val update = gateway.updateRequests.single()
            assertEquals(
                listOf("API_KEY" to "typed-value"),
                update.env!!.map { it.name to it.value },
            )
            assertFalse(update.toString().contains("typed-value"))
        }

    @Test
    fun an_unedited_argument_list_is_sent_as_it_was_saved() =
        runTest(dispatcher) {
            val saved = listOf("--option", "", "two\nlines", "server")
            val vm = editModel(savedServer(args = saved))
            vm.onEnvironmentValueChange(0, "typed-value")
            vm.add()
            advanceUntilIdle()

            assertEquals(saved, gateway.updateRequests.single().args)
        }

    @Test
    fun an_edited_argument_text_replaces_the_saved_list() =
        runTest(dispatcher) {
            val vm = editModel(savedServer(args = listOf("--option", "", "server")))
            vm.onArgumentsChange("--option\nother")
            vm.add()
            advanceUntilIdle()

            assertEquals(listOf("--option", "other"), gateway.updateRequests.single().args)
        }

    @Test
    fun the_environment_takes_at_most_16_rows_in_edit_mode_too() =
        runTest(dispatcher) {
            val state =
                AddStdioMcpServerUiState(
                    editingId = "docs-search",
                    environment = List(MCP_MAX_ENVIRONMENT_ENTRIES) { StdioEnvironmentDraft() },
                )
            assertFalse(state.canAddEnvironment)
        }

    private fun savedServer(args: List<String> = listOf("-y", "server-docs")): McpServer =
        sampleServer(id = "docs-search").copy(
            transport = McpTransport.Stdio,
            displayCommand = "npx -y server-docs",
            command = "npx",
            args = args,
            url = "",
            headerNames = emptyList(),
            envNames = listOf("API_KEY"),
        )
}
