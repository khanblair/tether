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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class AddStdioMcpServerViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun valid_stdio_form_sends_lines_as_arguments_and_hides_environment_values() =
        runTest(dispatcher) {
            gateway.nextId = "local"
            gateway.serverList +=
                sampleServer("local").copy(
                    transport = McpTransport.Stdio,
                    displayCommand = "API_KEY=<redacted> node server.js --stdio",
                    envNames = listOf("API_KEY"),
                )
            val vm = AddStdioMcpServerViewModel(gateway, dispatcher)
            vm.onNameChange("local")
            vm.onCommandChange("node")
            vm.onArgumentsChange("server.js\n--stdio")
            vm.addEnvironment()
            vm.onEnvironmentNameChange(0, "API_KEY")
            vm.onEnvironmentValueChange(0, "secret-value")
            vm.add()
            advanceUntilIdle()

            val request = gateway.addStdioRequests.single()
            assertEquals(listOf("server.js", "--stdio"), request.args)
            assertEquals("secret-value", request.environment.single().value)
            assertFalse(request.environment.toString().contains("secret-value"))
            assertFalse(
                vm.state.value
                    .toString()
                    .contains("secret-value"),
            )
            assertEquals("API_KEY=<redacted> node server.js --stdio", vm.state.value.displayCommand)
            assertTrue(
                vm.state.value.environment
                    .isEmpty(),
            )
        }

    @Test
    fun an_core_validation_failure_is_shown_as_a_specific_problem() =
        runTest(dispatcher) {
            val vm = AddStdioMcpServerViewModel(gateway, dispatcher)
            vm.onNameChange("local")
            vm.onCommandChange("node")
            gateway.failNext = McpFailure(McpProblem.LinuxModeRequired)
            vm.add()
            advanceUntilIdle()

            assertEquals(McpProblem.LinuxModeRequired, vm.state.value.problem)
            assertFalse(vm.state.value.adding)
        }
}
