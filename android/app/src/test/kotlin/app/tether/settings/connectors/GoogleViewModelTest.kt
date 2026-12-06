package app.tether.settings.connectors

import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class GoogleViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private var clock = START_MS

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(gateway: FakeGoogleGateway): GoogleViewModel =
        GoogleViewModel(gateway = gateway, io = dispatcher, now = { clock }).also {
            dispatcher.scheduler.advanceUntilIdle()
        }

    private fun settle() = dispatcher.scheduler.advanceUntilIdle()

    private fun GoogleViewModel.screen(): GoogleScreenState = state.value.screen

    @Test
    fun an_available_signed_out_account_loads_as_signed_out() {
        val vm = viewModel(FakeGoogleGateway())

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
    }

    @Test
    fun a_build_without_google_loads_as_not_available() {
        val gateway =
            FakeGoogleGateway(
                current = GoogleStatus(available = false, signedIn = false, account = null),
            )

        assertEquals(GoogleScreenState.NotAvailable, viewModel(gateway).screen())
    }

    @Test
    fun a_signed_in_account_loads_with_its_address() {
        val gateway = FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus())

        assertEquals(
            GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            viewModel(gateway).screen(),
        )
    }

    @Test
    fun a_failed_first_read_shows_the_failure_and_retry_loads_the_status() {
        val gateway = FakeGoogleGateway().apply { statusFailure = GoogleFailure.Offline }
        val vm = viewModel(gateway)
        assertEquals(GoogleScreenState.Failed(GoogleFailure.Offline), vm.screen())

        gateway.statusFailure = null
        vm.refresh()
        settle()

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
    }

    @Test
    fun a_refresh_keeps_the_shown_status_and_picks_up_a_change() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)
        gateway.current = FakeGoogleGateway.signedInStatus()

        vm.refresh()
        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
        settle()

        assertEquals(
            GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            vm.screen(),
        )
    }

    @Test
    fun a_failed_refresh_keeps_the_shown_status() {
        val gateway = FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus())
        val vm = viewModel(gateway)
        gateway.statusFailure = GoogleFailure.Offline

        vm.refresh()
        settle()

        assertEquals(
            GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            vm.screen(),
        )
    }

    @Test
    fun a_refresh_does_not_replace_a_sign_in_that_is_waiting() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)
        gateway.whileCompleting = { vm.refresh() }

        vm.signIn()
        settle()

        assertEquals(1, gateway.statusCalls)
        assertEquals(
            GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            vm.screen(),
        )
    }

    @Test
    fun a_read_that_a_sign_in_and_cancel_overtook_does_not_replace_the_screen() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)
        gateway.current = FakeGoogleGateway.signedInStatus()
        gateway.whileReading = {
            vm.signIn()
            vm.cancelSignIn()
        }

        vm.refresh()
        settle()

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
    }

    @Test
    fun a_finished_sign_in_shows_the_signed_in_account() {
        val gateway = FakeGoogleGateway(account = "blair@example.com")
        val vm = viewModel(gateway)

        vm.signIn()
        settle()

        assertEquals(1, gateway.completeCalls)
        assertEquals(
            GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            vm.screen(),
        )
    }

    @Test
    fun a_denied_sign_in_shows_the_denied_notice() {
        val vm = signInFailing(GoogleFailure.Denied)

        assertEquals(GoogleScreenState.SignedOut(GoogleNotice.Denied), vm.screen())
    }

    @Test
    fun an_expired_code_shows_the_expired_notice() {
        val vm = signInFailing(GoogleFailure.Expired)

        assertEquals(GoogleScreenState.SignedOut(GoogleNotice.Expired), vm.screen())
    }

    @Test
    fun an_offline_sign_in_shows_the_offline_notice() {
        val vm = signInFailing(GoogleFailure.Offline)

        assertEquals(GoogleScreenState.SignedOut(GoogleNotice.Offline), vm.screen())
    }

    @Test
    fun an_unknown_sign_in_failure_shows_the_unknown_notice() {
        val vm = signInFailing(GoogleFailure.Unknown)

        assertEquals(GoogleScreenState.SignedOut(GoogleNotice.Unknown), vm.screen())
    }

    @Test
    fun a_sign_in_that_cannot_start_shows_the_notice_for_its_failure() {
        val gateway = FakeGoogleGateway().apply { startFailure = GoogleFailure.Offline }
        val vm = viewModel(gateway)

        vm.signIn()
        settle()

        assertEquals(GoogleScreenState.SignedOut(GoogleNotice.Offline), vm.screen())
    }

    @Test
    fun a_cancelled_sign_in_returns_to_signed_out_with_no_notice() {
        val gateway = FakeGoogleGateway().apply { completeFailure = GoogleCancelled() }
        val vm = viewModel(gateway)

        vm.signIn()
        settle()

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
    }

    @Test
    fun cancel_shows_signed_out_at_once_and_a_late_start_is_dropped() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)

        vm.signIn()
        vm.cancelSignIn()
        settle()

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
        assertEquals(1, gateway.cancelCalls)
        assertEquals(0, gateway.completeCalls)
    }

    @Test
    fun a_second_sign_in_while_one_runs_is_ignored() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)

        vm.signIn()
        vm.signIn()
        settle()

        assertEquals(1, gateway.startCalls)
        assertEquals(1, gateway.completeCalls)
    }

    @Test
    fun a_confirmed_disconnect_signs_out_with_no_notice() {
        val gateway = FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus())
        val vm = viewModel(gateway)

        vm.requestDisconnect()
        vm.confirmDisconnect()
        settle()

        assertEquals(1, gateway.disconnectCalls)
        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
        assertFalse(vm.state.value.confirmingDisconnect)
    }

    @Test
    fun an_unconfirmed_disconnect_signs_out_with_the_unconfirmed_notice() {
        val gateway =
            FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus()).apply {
                disconnectResult = false
            }
        val vm = viewModel(gateway)

        vm.requestDisconnect()
        vm.confirmDisconnect()
        settle()

        assertEquals(
            GoogleScreenState.SignedOut(GoogleNotice.DisconnectUnconfirmed),
            vm.screen(),
        )
    }

    @Test
    fun a_thrown_disconnect_signs_out_with_the_unconfirmed_notice() {
        val gateway =
            FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus()).apply {
                disconnectFailure = GoogleFailure.Offline
            }
        val vm = viewModel(gateway)

        vm.requestDisconnect()
        vm.confirmDisconnect()
        settle()

        assertEquals(
            GoogleScreenState.SignedOut(GoogleNotice.DisconnectUnconfirmed),
            vm.screen(),
        )
        assertFalse(vm.state.value.confirmingDisconnect)
    }

    @Test
    fun the_disconnect_sheet_opens_and_closes_without_signing_out() {
        val gateway = FakeGoogleGateway(current = FakeGoogleGateway.signedInStatus())
        val vm = viewModel(gateway)

        vm.requestDisconnect()
        assertTrue(vm.state.value.confirmingDisconnect)

        vm.dismissDisconnect()
        settle()

        assertFalse(vm.state.value.confirmingDisconnect)
        assertEquals(0, gateway.disconnectCalls)
    }

    @Test
    fun dismiss_notice_clears_the_notice() {
        val vm = signInFailing(GoogleFailure.Denied)

        vm.dismissNotice()

        assertEquals(GoogleScreenState.SignedOut(notice = null), vm.screen())
    }

    /** Starts a sign-in on a gateway whose completion fails with [failure], and settles. */
    private fun signInFailing(failure: GoogleFailure): GoogleViewModel {
        val gateway = FakeGoogleGateway().apply { completeFailure = GoogleCallFailed(failure) }
        val vm = viewModel(gateway)
        vm.signIn()
        settle()
        return vm
    }

    private companion object {
        const val START_MS = 1_000_000L
    }

    @Test
    fun the_code_is_on_screen_while_the_sign_in_waits() {
        val gateway = FakeGoogleGateway()
        val vm = viewModel(gateway)
        var seen: GoogleScreenState? = null
        gateway.whileCompleting = { seen = vm.screen() }

        vm.signIn()
        settle()

        assertEquals(GoogleScreenState.SigningIn(gateway.code, openedAtMs = START_MS), seen)
    }

    @Test
    fun leaving_the_screen_cancels_a_sign_in_that_is_waiting() {
        val gateway = FakeGoogleGateway()
        val store = ViewModelStore()
        val vm =
            ViewModelProvider(
                store,
                viewModelFactory {
                    initializer { GoogleViewModel(gateway, io = dispatcher, now = { clock }) }
                },
            )[GoogleViewModel::class.java]
        settle()
        gateway.whileCompleting = { store.clear() }

        vm.signIn()
        settle()

        assertEquals(1, gateway.cancelCalls)
    }

    @Test
    fun leaving_the_screen_with_no_sign_in_running_cancels_nothing() {
        val gateway = FakeGoogleGateway()
        val store = ViewModelStore()
        ViewModelProvider(
            store,
            viewModelFactory {
                initializer { GoogleViewModel(gateway, io = dispatcher, now = { clock }) }
            },
        )[GoogleViewModel::class.java]
        settle()

        store.clear()

        assertEquals(0, gateway.cancelCalls)
    }
}
