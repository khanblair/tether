package app.tether.settings.connectors

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class ConnectorViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private var clock = START_MS

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(gateway: FakeConnectorsGateway): ConnectorViewModel =
        ConnectorViewModel(gateway = gateway, io = dispatcher, now = { clock }).also {
            dispatcher.scheduler.advanceUntilIdle()
        }

    private fun settle() = dispatcher.scheduler.advanceUntilIdle()

    private fun ConnectorViewModel.status(): ConnectorStatus =
        (state.value.screen as ConnectorScreenState.Content).status

    @Test
    fun the_status_loads_when_the_screen_opens() {
        val vm = viewModel(FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus()))

        assertTrue(vm.status().configured)
        assertEquals(
            "Blair",
            vm
                .status()
                .linkedChats
                .single()
                .label,
        )
    }

    @Test
    fun a_failed_first_read_shows_the_failure_and_retry_loads_the_status() {
        val gateway = FakeConnectorsGateway().apply { statusFailure = ConnectorFailure.Offline }
        val vm = viewModel(gateway)
        assertEquals(
            ConnectorScreenState.Failed(ConnectorFailure.Offline),
            vm.state.value.screen,
        )

        gateway.statusFailure = null
        vm.refresh()
        settle()

        assertFalse(vm.status().configured)
    }

    @Test
    fun a_good_token_clears_the_field_and_shows_the_bot_name() {
        val gateway = FakeConnectorsGateway()
        val vm = viewModel(gateway)

        vm.editToken("  123456789:ABC  ")
        vm.saveToken()
        settle()

        assertEquals(listOf("123456789:ABC"), gateway.savedTokens)
        assertEquals("", vm.state.value.tokenText)
        assertFalse(vm.state.value.saving)
        assertTrue(vm.status().configured)
        assertEquals("tether_bot", vm.status().botName)
    }

    @Test
    fun a_bad_token_shows_bad_token_and_keeps_the_field_text() {
        val gateway = FakeConnectorsGateway().apply { saveFailure = ConnectorFailure.BadToken }
        val vm = viewModel(gateway)

        vm.editToken("not-a-token")
        vm.saveToken()
        settle()

        assertEquals(ConnectorFailure.BadToken, vm.state.value.failure)
        assertEquals("not-a-token", vm.state.value.tokenText)
        assertFalse(vm.state.value.saving)
        assertFalse(vm.status().configured)
    }

    @Test
    fun an_empty_token_makes_no_call_and_shows_the_empty_field_error() {
        val gateway = FakeConnectorsGateway()
        val vm = viewModel(gateway)

        vm.editToken("   ")
        vm.saveToken()
        settle()

        assertTrue(gateway.savedTokens.isEmpty())
        assertTrue(vm.state.value.tokenEmpty)
    }

    @Test
    fun starting_pairing_shows_the_code_and_its_countdown() {
        val gateway =
            FakeConnectorsGateway(
                current = FakeConnectorsGateway.pairedStatus(),
                offer = PairingOffer(code = "492817", openUntilMs = START_MS + 581_000L),
            )
        val vm = viewModel(gateway)

        vm.startPairing()
        settle()

        assertEquals(
            "492817",
            vm.state.value.pairing
                ?.code,
        )
        assertEquals(
            "9:41",
            pairingCountdown(
                vm.state.value.pairing!!
                    .openUntilMs,
                vm.state.value.nowMs,
            ),
        )
    }

    @Test
    fun the_countdown_ends_and_the_code_goes_away() {
        val gateway =
            FakeConnectorsGateway(
                current = FakeConnectorsGateway.pairedStatus(),
                offer = PairingOffer(code = "492817", openUntilMs = START_MS + PAIRING_MS),
            )
        val vm = viewModel(gateway)
        vm.startPairing()
        settle()

        clock += PAIRING_MS - 1L
        vm.tick()
        assertEquals(
            "492817",
            vm.state.value.pairing
                ?.code,
        )

        clock += 1L
        vm.tick()

        assertNull(vm.state.value.pairing)
        assertTrue(vm.state.value.pairingExpired)
    }

    @Test
    fun unpair_removes_the_chat_and_reads_the_status_again() {
        val gateway = FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus())
        val vm = viewModel(gateway)

        vm.unpair("1001")
        settle()

        assertEquals(listOf("1001"), gateway.unpaired)
        assertTrue(vm.status().linkedChats.isEmpty())
    }

    @Test
    fun clear_needs_the_confirm_step_before_it_removes_anything() {
        val gateway = FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus())
        val vm = viewModel(gateway)

        vm.requestClear()
        settle()
        assertTrue(vm.state.value.confirmingClear)
        assertEquals(0, gateway.clearCalls)

        vm.confirmClear()
        settle()

        assertEquals(1, gateway.clearCalls)
        assertFalse(vm.state.value.confirmingClear)
        assertFalse(vm.status().configured)
    }

    @Test
    fun dismissing_the_clear_sheet_removes_nothing() {
        val gateway = FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus())
        val vm = viewModel(gateway)

        vm.requestClear()
        vm.dismissClear()
        settle()

        assertFalse(vm.state.value.confirmingClear)
        assertEquals(0, gateway.clearCalls)
        assertTrue(vm.status().configured)
    }

    @Test
    fun a_failed_clear_keeps_the_chats_and_the_sheet_open_with_the_reason() {
        val gateway =
            FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus()).apply {
                clearFailure = ConnectorFailure.Busy
            }
        val vm = viewModel(gateway)

        vm.requestClear()
        vm.confirmClear()
        settle()

        assertTrue(vm.state.value.confirmingClear)
        assertEquals(ConnectorFailure.Busy, vm.state.value.failure)
        assertTrue(vm.status().configured)
        assertEquals(1, vm.status().linkedChats.size)
    }

    @Test
    fun the_service_switch_calls_the_gateway_with_the_new_value() {
        val gateway = FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus())
        val vm = viewModel(gateway)

        vm.toggleService()
        settle()
        assertEquals(listOf(false), gateway.serviceCalls)
        assertFalse(vm.status().serviceOn)

        vm.toggleService()
        settle()
        assertEquals(listOf(false, true), gateway.serviceCalls)
        assertTrue(vm.status().serviceOn)
    }

    @Test
    fun a_failed_service_switch_keeps_the_old_state() {
        val gateway =
            FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus()).apply {
                serviceFailure = ConnectorFailure.Offline
            }
        val vm = viewModel(gateway)
        val before = vm.status()

        vm.toggleService()
        settle()

        assertEquals(ConnectorFailure.Offline, vm.state.value.failure)
        assertEquals(before, vm.status())
        assertFalse(vm.state.value.busy)
    }

    @Test
    fun a_failed_refresh_keeps_the_loaded_status_on_screen() {
        val gateway = FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus())
        val vm = viewModel(gateway)
        val before = vm.status()

        gateway.statusFailure = ConnectorFailure.Conflict
        vm.refresh()
        settle()

        assertEquals(before, vm.status())
        assertEquals(ConnectorFailure.Conflict, vm.state.value.failure)
    }

    @Test
    fun a_failed_pairing_shows_busy_and_shows_no_code() {
        val gateway =
            FakeConnectorsGateway(current = FakeConnectorsGateway.pairedStatus()).apply {
                pairFailure = ConnectorFailure.Busy
            }
        val vm = viewModel(gateway)

        vm.startPairing()
        settle()

        assertNull(vm.state.value.pairing)
        assertEquals(ConnectorFailure.Busy, vm.state.value.failure)
    }

    private companion object {
        const val START_MS = 1_000_000L
        const val PAIRING_MS = 600_000L
    }
}
