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

/** Add-mode placeholder fields, and the edit form of an HTTPS server. */
@OptIn(ExperimentalCoroutinesApi::class)
class AddMcpServerEditTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.addModel(): AddMcpServerViewModel {
        val vm = AddMcpServerViewModel(gateway, dispatcher)
        advanceUntilIdle()
        return vm
    }

    private fun TestScope.editModel(server: McpServer = savedServer()): AddMcpServerViewModel {
        val vm = AddMcpServerViewModel(gateway, dispatcher, editing = server)
        advanceUntilIdle()
        return vm
    }

    @Test
    fun add_mode_gives_one_secret_field_per_placeholder_and_requires_each() =
        runTest(dispatcher) {
            val vm = addModel()
            vm.onNameChange("docs-search")
            vm.onUrlChange("https://mcp.example.com/\${A}/\${B}/\${A}")
            assertEquals(
                listOf("A", "B"),
                vm.state.value.urlSecrets
                    .map { it.name },
            )
            assertFalse(vm.state.value.canAdd)
            vm.onUrlSecretValueChange(0, "a-key")
            assertFalse(vm.state.value.canAdd)
            vm.onUrlSecretValueChange(1, "b-key")
            assertTrue(vm.state.value.canAdd)
        }

    @Test
    fun removing_a_placeholder_from_the_address_drops_its_field() =
        runTest(dispatcher) {
            val vm = addModel()
            vm.onNameChange("docs-search")
            vm.onUrlChange("https://mcp.example.com/\${A}")
            vm.onUrlSecretValueChange(0, "a-key")
            vm.onUrlChange("https://mcp.example.com/docs")
            assertTrue(
                vm.state.value.urlSecrets
                    .isEmpty(),
            )
            assertTrue(vm.state.value.canAdd)
        }

    @Test
    fun a_successful_add_sends_placeholder_values_then_clears_them() =
        runTest(dispatcher) {
            val vm = addModel()
            vm.onNameChange("docs-search")
            vm.onUrlChange("https://mcp.example.com/\${A}")
            vm.onUrlSecretValueChange(0, "a-key-123")
            vm.add()
            advanceUntilIdle()

            val request = gateway.addRequests.single()
            assertEquals(listOf("A" to "a-key-123"), request.urlSecrets)
            assertTrue(
                vm.state.value.urlSecrets
                    .all { it.value.isEmpty() },
            )
            assertFalse(
                vm.state.value
                    .toString()
                    .contains("a-key-123"),
            )
        }

    @Test
    fun edit_prefills_name_address_and_one_row_per_saved_header() =
        runTest(dispatcher) {
            val vm = editModel()
            val state = vm.state.value
            assertTrue(state.editing)
            assertEquals("docs-search", state.name)
            assertEquals("https://mcp.example.com/docs/\${TOKEN}", state.url)
            assertEquals(
                listOf("Authorization", "X-Team"),
                state.headers.map { it.name },
            )
            assertTrue(state.headers.all { it.value.isEmpty() })
            assertEquals(listOf("TOKEN"), state.urlSecrets.map { it.name })
            assertTrue(state.canAdd)
        }

    @Test
    fun edit_sends_null_for_kept_values_and_the_typed_value_for_a_changed_one() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.onHeaderValueChange(0, "Bearer new-token")
            vm.add()
            advanceUntilIdle()

            val update = gateway.updateRequests.single()
            assertEquals("docs-search", update.id)
            assertEquals("docs-search", update.name)
            assertEquals("https://mcp.example.com/docs/\${TOKEN}", update.url)
            assertNull(update.command)
            assertNull(update.args)
            assertEquals(
                listOf("Authorization" to "Bearer new-token", "X-Team" to null),
                update.headers!!.map { it.name to it.value },
            )
            assertEquals(listOf("TOKEN" to null), update.urlSecrets!!.map { it.name to it.value })
            assertEquals(emptyList<McpSecretUpdate>(), update.env)
            assertFalse(update.toString().contains("new-token"))
        }

    @Test
    fun edit_saves_through_update_and_never_through_add() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.add()
            advanceUntilIdle()
            assertTrue(gateway.addRequests.isEmpty())
            assertEquals(1, gateway.updateRequests.size)
        }

    @Test
    fun edit_runs_one_test_after_the_update_and_shows_the_result() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.add()
            advanceUntilIdle()

            assertEquals(
                listOf("update:docs-search", "test:docs-search"),
                gateway.calls.filter { it.startsWith("update") || it.startsWith("test") },
            )
            val state = vm.state.value
            assertEquals("docs-search", state.addedId)
            assertFalse(state.testing)
            assertEquals(
                McpTestResult.Connected(FakeMcpGateway.DEFAULT_TOOL_COUNT),
                state.testResult,
            )
            assertFalse(state.canAdd)
        }

    @Test
    fun edit_failure_keeps_the_form_open_with_the_problem() =
        runTest(dispatcher) {
            val vm = editModel()
            gateway.failNext = McpFailure(McpProblem.Unavailable)
            vm.add()
            advanceUntilIdle()

            val state = vm.state.value
            assertNull(state.addedId)
            assertEquals(McpProblem.Unavailable, state.problem)
            assertFalse(state.adding)
            assertTrue(gateway.updateRequests.isEmpty())
        }

    @Test
    fun a_new_header_name_needs_a_value_and_a_renamed_row_does_too() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.addHeader()
            vm.onHeaderNameChange(2, "X-New")
            assertFalse(vm.state.value.canAdd)
            vm.onHeaderValueChange(2, "value")
            assertTrue(vm.state.value.canAdd)

            vm.onHeaderNameChange(1, "X-Other")
            vm.onHeaderValueChange(2, "")
            assertFalse(vm.state.value.canAdd)
        }

    @Test
    fun a_saved_header_name_keeps_its_value_when_the_case_changes() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.onHeaderNameChange(0, "authorization")
            assertTrue(vm.state.value.canAdd)
        }

    @Test
    fun a_new_placeholder_needs_a_value_and_a_saved_one_may_stay_empty() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.onUrlChange("https://mcp.example.com/docs/\${TOKEN}/\${NEW}")
            assertEquals(
                listOf("TOKEN", "NEW"),
                vm.state.value.urlSecrets
                    .map { it.name },
            )
            assertFalse(vm.state.value.canAdd)
            vm.onUrlSecretValueChange(1, "new-value")
            assertTrue(vm.state.value.canAdd)
        }

    @Test
    fun edit_keeps_a_typed_placeholder_value_when_the_address_changes_again() =
        runTest(dispatcher) {
            val vm = editModel()
            vm.onUrlChange("https://mcp.example.com/\${TOKEN}/\${NEW}")
            vm.onUrlSecretValueChange(1, "typed")
            vm.onUrlChange("https://mcp.example.com/\${NEW}")
            assertEquals(
                "typed",
                vm.state.value.urlSecrets
                    .single()
                    .value,
            )
        }

    private fun savedServer(): McpServer =
        sampleServer(id = "docs-search").copy(
            url = "https://mcp.example.com/docs/\${TOKEN}",
            headerNames = listOf("Authorization", "X-Team"),
            urlSecretNames = listOf("TOKEN"),
        )
}
