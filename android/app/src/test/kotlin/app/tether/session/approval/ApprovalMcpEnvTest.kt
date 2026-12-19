package app.tether.session.approval

import app.tether.session.agent.AgentLoopException
import app.tether.session.agent.AgentLoopFailure
import app.tether.session.agent.ApprovalUi
import app.tether.session.agent.FakeAgentLoopGateway
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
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
class ApprovalMcpEnvTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeAgentLoopGateway()
    private val waiting =
        MutableStateFlow(
            listOf(
                ApprovalUi("web", "mcp_add_server", "https://mcp.example.test/mcp"),
                ApprovalUi(
                    "local",
                    "mcp_add_server",
                    "API_KEY=<secret> REGION=<secret> npx -y @acme/server",
                ),
                ApprovalUi(
                    "http",
                    "mcp_add_server",
                    "https://mcp.example.test/mcp\n" +
                        "secret API_KEY | in the URL as \${API_KEY}\n" +
                        "secret X-API-Key | header, sent as: <secret>",
                ),
                ApprovalUi(
                    "update",
                    "mcp_update_server",
                    "update docs: address unchanged\nsecret TOKEN | environment variable",
                ),
                ApprovalUi(
                    "update-none",
                    "mcp_update_server",
                    "update docs: https://new.example.test/mcp",
                ),
            ),
        )
    private val resolved = mutableListOf<String>()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun TestScope.model(): ApprovalViewModel {
        val vm =
            ApprovalViewModel(
                sessionId = "s1",
                approvals = waiting,
                gateway = gateway,
                onResolved = { resolved += it },
                io = dispatcher,
            )
        advanceUntilIdle()
        return vm
    }

    @Test
    fun allowing_a_web_server_approves_at_once() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("web")
            advanceUntilIdle()
            assertEquals(listOf("approve:s1,web,false"), gateway.log)
            assertEquals(listOf("web"), resolved)
        }

    @Test
    fun allowing_a_local_server_with_names_opens_the_values_sheet_and_approves_nothing() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("local")
            advanceUntilIdle()
            assertEquals(ApprovalSheet.McpEnv("local"), vm.state.value.sheet)
            assertTrue(gateway.log.isEmpty())
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun confirming_stages_the_values_then_approves_in_that_order() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("local")
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k-123", "REGION" to "eu"))
            advanceUntilIdle()
            assertEquals(
                listOf("stageMcpEnv:local,[API_KEY, REGION]", "approve:s1,local,false"),
                gateway.log,
            )
            assertEquals(mapOf("API_KEY" to "k-123", "REGION" to "eu"), gateway.stagedEnv["local"])
            assertEquals(listOf("local"), resolved)
            assertNull(vm.state.value.sheet)
        }

    @Test
    fun the_log_and_the_state_never_hold_a_value() =
        runTest(dispatcher) {
            val vm = model()
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k-123", "REGION" to "eu"))
            advanceUntilIdle()
            assertFalse(gateway.log.any { it.contains("k-123") })
            assertFalse(
                vm.state.value
                    .toString()
                    .contains("k-123"),
            )
        }

    @Test
    fun a_missing_extra_or_empty_value_does_nothing() =
        runTest(dispatcher) {
            val vm = model()
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k-123"))
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k", "REGION" to "eu", "EXTRA" to "x"))
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k", "REGION" to ""))
            vm.confirmMcpEnv("web", mapOf("API_KEY" to "k"))
            advanceUntilIdle()
            assertTrue(gateway.log.isEmpty())
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun a_failed_approve_drops_the_staged_values_and_keeps_the_sheet_open() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("local")
            advanceUntilIdle()
            gateway.log.clear()
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k-123", "REGION" to "eu"))
            // The stage call passes, then approve fails once.
            gateway.callsBeforeFail = 1
            gateway.failNext = AgentLoopException(AgentLoopFailure.NotFound)
            advanceUntilIdle()
            assertEquals(
                listOf(
                    "stageMcpEnv:local,[API_KEY, REGION]",
                    "approve:s1,local,false",
                    "clearMcpEnv:local",
                ),
                gateway.log,
            )
            assertTrue(gateway.stagedEnv.isEmpty())
            assertEquals(AgentLoopFailure.NotFound, vm.state.value.failure)
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun a_failed_stage_approves_nothing() =
        runTest(dispatcher) {
            val vm = model()
            gateway.failNext = AgentLoopException(AgentLoopFailure.Unavailable)
            vm.confirmMcpEnv("local", mapOf("API_KEY" to "k-123", "REGION" to "eu"))
            advanceUntilIdle()
            assertEquals(listOf("stageMcpEnv:local,[API_KEY, REGION]"), gateway.log)
            assertEquals(AgentLoopFailure.Unavailable, vm.state.value.failure)
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun a_server_that_needs_no_values_has_no_always_allow_rule() {
        assertNull(alwaysAllowRule("mcp_add_server", "https://mcp.example.test/mcp"))
    }

    @Test
    fun neither_an_add_nor_an_update_offers_always_allow() {
        assertNull(
            alwaysAllowRule(
                "mcp_add_server",
                "https://mcp.example.test/mcp\nsecret API_KEY | in the URL as \${API_KEY}",
            ),
        )
        assertNull(
            alwaysAllowRule(
                "mcp_update_server",
                "update docs: address unchanged\nsecret TOKEN | environment variable",
            ),
        )
    }

    @Test
    fun allowing_an_http_add_with_secret_slots_opens_the_values_sheet() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("http")
            advanceUntilIdle()
            assertEquals(ApprovalSheet.McpEnv("http"), vm.state.value.sheet)
            assertTrue(gateway.log.isEmpty())
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun allowing_an_update_with_one_slot_opens_the_values_sheet() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("update")
            advanceUntilIdle()
            assertEquals(ApprovalSheet.McpEnv("update"), vm.state.value.sheet)
            assertTrue(gateway.log.isEmpty())
        }

    @Test
    fun allowing_an_update_without_slots_approves_at_once() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("update-none")
            advanceUntilIdle()
            assertEquals(listOf("approve:s1,update-none,false"), gateway.log)
            assertEquals(listOf("update-none"), resolved)
            assertNull(vm.state.value.sheet)
        }

    @Test
    fun confirming_an_http_add_stages_values_under_the_slot_names() =
        runTest(dispatcher) {
            val vm = model()
            vm.allow("http")
            vm.confirmMcpEnv("http", mapOf("API_KEY" to "k-1", "X-API-Key" to "h-2"))
            advanceUntilIdle()
            assertEquals(
                mapOf("API_KEY" to "k-1", "X-API-Key" to "h-2"),
                gateway.stagedEnv["http"],
            )
            assertEquals(listOf("http"), resolved)
            assertFalse(gateway.log.any { it.contains("k-1") || it.contains("h-2") })
        }

    @Test
    fun an_http_add_with_a_missing_slot_value_does_nothing() =
        runTest(dispatcher) {
            val vm = model()
            vm.confirmMcpEnv("http", mapOf("API_KEY" to "k-1"))
            vm.confirmMcpEnv("http", mapOf("API_KEY" to "k-1", "X-API-Key" to ""))
            advanceUntilIdle()
            assertTrue(gateway.log.isEmpty())
            assertTrue(resolved.isEmpty())
        }

    @Test
    fun confirming_an_update_stages_its_slot_then_approves() =
        runTest(dispatcher) {
            val vm = model()
            vm.confirmMcpEnv("update", mapOf("TOKEN" to "t-9"))
            advanceUntilIdle()
            assertEquals(mapOf("TOKEN" to "t-9"), gateway.stagedEnv["update"])
            assertEquals(listOf("update"), resolved)
        }
}
