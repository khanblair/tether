package app.tether.home

import app.tether.core.generated.ProviderView
import app.tether.design.components.SessionState
import app.tether.providers.FakeProviderGateway
import app.tether.providers.ProviderGateway
import app.tether.storage.backup.BackupFailure
import app.tether.storage.backup.RestoreApplied
import app.tether.storage.backup.RestoreStartHolder
import app.tether.storage.backup.RestoreStartOutcome
import app.tether.storage.backup.restoreBannerFor
import app.tether.updates.UpdatesUiState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.time.Instant
import java.time.ZoneId
import java.util.Locale

@OptIn(ExperimentalCoroutinesApi::class)
class DashboardViewModelTest {
    private val dispatcher = StandardTestDispatcher()
    private val gateway = FakeProviderGateway()
    private val now = Instant.parse("2026-11-19T12:00:00Z").toEpochMilli()
    private val updates =
        MutableStateFlow(UpdatesUiState(currentVersion = "0.0.3", installsInApp = true))

    private val sources =
        HomeSources(
            projects =
                object : ProjectsSource {
                    override fun projects() =
                        listOf(ProjectSummary("p", "p", "main", 0, now, false))
                },
            sessions =
                object : SessionsSource {
                    override fun sessions() =
                        listOf(SessionSummary("s", "t", "p", SessionState.Waiting, now))

                    override fun archivedSessions() = emptyList<SessionSummary>()
                },
            usage =
                object : UsageSource {
                    override fun usage() = UsageSnapshot.Empty
                },
            dismissals =
                object : FailureDismissals {
                    override fun isDismissed(
                        sessionId: String,
                        updatedAt: Long,
                    ) = false

                    override fun dismiss(
                        sessionId: String,
                        updatedAt: Long,
                    ) = Unit
                },
        )

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel() =
        DashboardViewModel(
            sources = sources,
            providers = gateway,
            updates = updates,
            clock = { now },
            zone = ZoneId.of("UTC"),
            locale = Locale.US,
            io = dispatcher,
        )

    @Test
    fun the_providers_are_null_until_the_dispatcher_runs_and_then_filled() =
        runTest(dispatcher) {
            gateway.keys[ProviderView.ANTHROPIC] = "key"
            val vm = viewModel()
            assertNull(vm.state.value.providers)
            advanceUntilIdle()
            val providers = vm.state.value.providers
            assertEquals(ProviderView.entries, providers?.map { it.provider })
            assertTrue(providers?.first { it.provider == ProviderView.ANTHROPIC }?.hasKey == true)
        }

    @Test
    fun a_core_failure_keeps_the_providers_hidden_and_the_rest_loaded() =
        runTest(dispatcher) {
            val failing =
                object : ProviderGateway by gateway {
                    override fun hasKey(provider: ProviderView): Boolean = error("core down")
                }
            val vm =
                DashboardViewModel(
                    sources = sources,
                    providers = failing,
                    updates = updates,
                    clock = { now },
                    zone = ZoneId.of("UTC"),
                    locale = Locale.US,
                    io = dispatcher,
                )
            advanceUntilIdle()
            assertNull(vm.state.value.providers)
            assertEquals(1, vm.state.value.projectCount)
        }

    @Test
    fun refresh_picks_up_a_changed_key_state() =
        runTest(dispatcher) {
            val vm = viewModel()
            advanceUntilIdle()
            gateway.keys[ProviderView.OPEN_AI] = "key"
            vm.refresh()
            advanceUntilIdle()
            val openAi =
                vm.state.value.providers
                    ?.first { it.provider == ProviderView.OPEN_AI }
            assertTrue(openAi?.hasKey == true)
        }

    @Test
    fun the_update_flow_changes_the_attention_list() =
        runTest(dispatcher) {
            val vm = viewModel()
            advanceUntilIdle()
            assertEquals(1, vm.state.value.attention.size)
            updates.value =
                UpdatesUiState(
                    currentVersion = "0.0.3",
                    installsInApp = true,
                    knownNewerVersion = "0.0.4",
                )
            advanceUntilIdle()
            assertEquals(2, vm.state.value.attention.size)
        }

    @Test
    fun a_restored_backup_is_read_once_and_dismissed() =
        runTest(dispatcher) {
            val holder = RestoreStartHolder()
            holder.publish(RestoreStartOutcome.Restored(applied = restoreApplied()))
            val reader = RestoreStartReader { holder.take() }
            val first = viewModelWithRestore(reader)
            val second = viewModelWithRestore(reader)

            assertEquals(
                restoreBannerFor(RestoreStartOutcome.Restored(restoreApplied())),
                first.state.value.restoreBanner,
            )
            first.dismissRestoreBanner()
            advanceUntilIdle()
            assertNull(first.state.value.restoreBanner)
            assertNull(second.state.value.restoreBanner)
        }

    @Test
    fun a_failed_restore_keeps_the_backup_failure_for_existing_copy() =
        runTest(dispatcher) {
            val reader =
                RestoreStartReader {
                    RestoreStartOutcome.Failed(BackupFailure.Corrupt)
                }

            val vm = viewModelWithRestore(reader)

            assertEquals(
                restoreBannerFor(RestoreStartOutcome.Failed(BackupFailure.Corrupt)),
                vm.state.value.restoreBanner,
            )
        }

    @Test
    fun no_pending_restore_shows_no_banner() =
        runTest(dispatcher) {
            val vm = viewModelWithRestore(RestoreStartReader { null })

            assertNull(vm.state.value.restoreBanner)
        }

    private fun viewModelWithRestore(reader: RestoreStartReader): DashboardViewModel =
        DashboardViewModel(
            sources = sources,
            providers = gateway,
            updates = updates,
            clock = { now },
            zone = ZoneId.of("UTC"),
            locale = Locale.US,
            io = dispatcher,
            restoreStartReader = reader,
        )

    private fun restoreApplied() = RestoreApplied(recovered = false, projectCount = 1L)
}
