package app.tether.settings.mcp

import kotlinx.coroutines.CoroutineDispatcher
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

@OptIn(ExperimentalCoroutinesApi::class)
class ImportMcpConfigViewModelTest {
    private val dispatcher: CoroutineDispatcher = StandardTestDispatcher()
    private val gateway = FakeMcpGateway()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.model(): ImportMcpConfigViewModel =
        ImportMcpConfigViewModel(gateway, dispatcher).also { advanceUntilIdle() }

    /** Pastes [text] and previews it, then waits for the core. */
    private fun TestScope.previewed(
        vm: ImportMcpConfigViewModel,
        text: String = CONFIG,
    ): ImportMcpConfigUiState {
        vm.onPasteChange(text)
        vm.preview()
        advanceUntilIdle()
        return vm.state.value
    }

    @Test
    fun a_preview_lists_each_server_and_its_variables() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs", variables = listOf("API_KEY"))),
                    variables = listOf("API_KEY"),
                )
            val vm = model()
            val state = previewed(vm)
            assertEquals(McpImportStep.Preview, state.step)
            assertEquals(listOf("docs"), state.preview?.servers?.map { it.name })
            assertEquals(listOf("API_KEY"), state.preview?.variables)
            assertNull(state.previewProblem)
            assertTrue(gateway.calls.contains("previewConfig"))
        }

    @Test
    fun a_preview_error_shows_a_problem_and_keeps_the_paste() =
        runTest(dispatcher) {
            gateway.failNext = McpFailure(McpProblem.Unavailable)
            val vm = model()
            val state = previewed(vm)
            assertEquals(McpImportStep.Paste, state.step)
            assertEquals(McpProblem.Unavailable, state.previewProblem)
            assertEquals(CONFIG, state.pastedText)
            assertNull(state.preview)
        }

    @Test
    fun a_preview_with_no_servers_has_nothing_to_import() =
        runTest(dispatcher) {
            gateway.previewResult = McpImportPreview(servers = emptyList(), variables = emptyList())
            val state = previewed(model())
            assertEquals(McpImportStep.Preview, state.step)
            assertTrue(
                state.preview
                    ?.servers
                    .orEmpty()
                    .isEmpty(),
            )
            assertFalse(state.canImport)
        }

    @Test
    fun import_waits_for_every_value_and_one_valid_server() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs", variables = listOf("API_KEY", "TOKEN"))),
                    variables = listOf("API_KEY", "TOKEN"),
                )
            val vm = model()
            previewed(vm)
            assertFalse(vm.state.value.canImport)
            vm.onValueChange("API_KEY", "a")
            assertFalse(vm.state.value.canImport)
            vm.onValueChange("TOKEN", "")
            assertFalse(vm.state.value.canImport)
            vm.onValueChange("TOKEN", "b")
            assertTrue(vm.state.value.canImport)
        }

    @Test
    fun import_stays_off_when_every_server_has_a_problem() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("old", problem = "Not supported.")),
                    variables = emptyList(),
                )
            val vm = model()
            previewed(vm)
            assertFalse(vm.state.value.canImport)
        }

    @Test
    fun typed_values_and_pasted_text_are_cleared_when_the_import_starts() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs", variables = listOf("API_KEY"))),
                    variables = listOf("API_KEY"),
                )
            gateway.importResults = listOf(McpImportResult("docs", "id-docs", null))
            val vm = model()
            previewed(vm)
            vm.onValueChange("API_KEY", "typed-value")
            vm.importConfig()
            val during = vm.state.value
            assertEquals(McpImportStep.Importing, during.step)
            assertEquals("", during.pastedText)
            assertTrue(during.values.isEmpty())
            advanceUntilIdle()
            assertEquals(McpImportStep.Done, vm.state.value.step)
            assertEquals(CONFIG, gateway.importRequests.single().text)
            assertEquals(
                listOf("API_KEY" to "typed-value"),
                gateway.importRequests
                    .single()
                    .values
                    .map { it.name to it.value },
            )
        }

    @Test
    fun each_remote_server_is_tested_once_and_each_local_one_is_not() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs"), local("wiki")),
                    variables = emptyList(),
                )
            gateway.importResults =
                listOf(
                    McpImportResult("docs", "id-docs", null),
                    McpImportResult("wiki", "id-wiki", null),
                )
            val vm = model()
            previewed(vm)
            vm.importConfig()
            advanceUntilIdle()
            assertEquals(
                listOf("importConfig", "test:id-docs"),
                gateway.calls.filter { it == "importConfig" || it.startsWith("test:") },
            )
            val rows = vm.state.value.results
            assertEquals(
                McpImportOutcome.Connected(FakeMcpGateway.DEFAULT_TOOL_COUNT),
                rows[0].outcome,
            )
            assertEquals(McpImportOutcome.Saved, rows[1].outcome)
        }

    @Test
    fun a_failed_remote_test_is_listed_as_failed() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(servers = listOf(remote("docs")), variables = emptyList())
            gateway.importResults = listOf(McpImportResult("docs", "id-docs", null))
            gateway.failingTestIds += "id-docs"
            val vm = model()
            previewed(vm)
            vm.importConfig()
            advanceUntilIdle()
            assertEquals(
                McpImportOutcome.Failed,
                vm.state.value.results
                    .single()
                    .outcome,
            )
        }

    @Test
    fun a_problem_server_is_listed_and_skipped_while_the_others_import() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs"), remote("old", problem = "Not supported.")),
                    variables = emptyList(),
                )
            gateway.importResults =
                listOf(
                    McpImportResult("docs", "id-docs", null),
                    McpImportResult("old", null, "Not supported."),
                )
            val vm = model()
            val preview = previewed(vm).preview
            assertEquals(1, preview?.validCount)
            assertEquals("Not supported.", preview?.servers?.last()?.problem)
            vm.importConfig()
            advanceUntilIdle()
            val rows = vm.state.value.results
            assertEquals(listOf("docs", "old"), rows.map { it.name })
            assertEquals(McpImportOutcome.Skipped, rows[1].outcome)
            assertEquals("Not supported.", rows[1].problem)
            assertEquals(listOf("test:id-docs"), gateway.calls.filter { it.startsWith("test:") })
        }

    @Test
    fun an_import_error_goes_back_to_paste_with_a_problem() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(servers = listOf(remote("docs")), variables = emptyList())
            val vm = model()
            previewed(vm)
            gateway.failNext = McpFailure(McpProblem.Unavailable)
            vm.importConfig()
            advanceUntilIdle()
            val state = vm.state.value
            assertEquals(McpImportStep.Paste, state.step)
            assertEquals(McpProblem.Unavailable, state.importProblem)
            assertNull(state.preview)
        }

    @Test
    fun toString_never_shows_the_pasted_text_or_a_typed_value() =
        runTest(dispatcher) {
            gateway.previewResult =
                McpImportPreview(
                    servers = listOf(remote("docs", variables = listOf("API_KEY"))),
                    variables = listOf("API_KEY"),
                )
            val vm = model()
            previewed(vm, text = "Authorization=literal-pasted-key")
            vm.onValueChange("API_KEY", "typed-secret-value")
            val state = vm.state.value.toString()
            assertFalse(state.contains("literal-pasted-key"))
            assertFalse(state.contains("typed-secret-value"))
            val entry = McpEnvironmentEntry("API_KEY", "typed-secret-value").toString()
            assertFalse(entry.contains("typed-secret-value"))
            val request = ConfigImportRequest("literal-pasted-key", emptyList()).toString()
            assertFalse(request.contains("literal-pasted-key"))
        }

    private fun remote(
        name: String,
        variables: List<String> = emptyList(),
        problem: String? = null,
    ) = McpImportServer(
        name = name,
        transport = "http",
        address = "https://mcp.example.com/$name",
        headers = variables.map { McpImportSlot(it, "Bearer ", needsValue = true) },
        env = emptyList(),
        urlSecrets = emptyList(),
        notes = emptyList(),
        problem = problem,
    )

    private fun local(name: String) =
        McpImportServer(
            name = name,
            transport = McpImportServer.TRANSPORT_STDIO,
            address = "npx wiki",
            headers = emptyList(),
            env = emptyList(),
            urlSecrets = emptyList(),
            notes = emptyList(),
            problem = null,
        )

    companion object {
        private const val CONFIG =
            """{"mcpServers":{"docs":{"type":"http","url":"https://mcp.example.com/docs"}}}"""
    }
}
