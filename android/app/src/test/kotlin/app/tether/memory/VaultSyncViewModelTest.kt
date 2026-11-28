package app.tether.memory

import app.tether.core.generated.ImportMode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test

/** A gateway that records each call. [failWith] makes the next calls throw that problem. */
private class FakeVaultSyncGateway(
    var saved: VaultUri? = null,
    var failWith: VaultSyncProblem? = null,
) : VaultSyncGateway {
    val calls = mutableListOf<String>()
    var importSummary =
        ImportSummary(imported = 4, skipped = 1, conflicts = 0, rejected = emptyList())
    var syncSummary =
        SyncSummary(
            copiedToPrivate = listOf("a.md", "b.md", "c.md"),
            copiedToShared = listOf("d.md", "e.md"),
            conflicts = listOf("c.md"),
            rejected = emptyList(),
        )

    override fun exportTo(destination: VaultUri) {
        calls += "export:${destination.raw}"
        throwIfFailing()
    }

    override fun importFrom(
        source: VaultUri,
        mode: ImportMode,
    ): ImportSummary {
        calls += "import:${source.raw}:$mode"
        throwIfFailing()
        return importSummary
    }

    override fun syncWith(tree: VaultUri): SyncSummary {
        calls += "sync:${tree.raw}"
        throwIfFailing()
        return syncSummary
    }

    override fun savedFolder(): VaultUri? = saved

    override fun saveFolder(tree: VaultUri) {
        calls += "save:${tree.raw}"
        throwIfFailing()
        saved = tree
    }

    override fun clearFolder() {
        calls += "clear"
        saved = null
    }

    override fun folderName(tree: VaultUri): String? = "Notes"

    private fun throwIfFailing() {
        failWith?.let { throw VaultSyncFailure(it) }
    }
}

/** The headline the view model shows for [action], or null when it has none. */
private fun headlineOf(
    vm: VaultSyncViewModel,
    action: VaultSyncAction,
): VaultSyncHeadline? {
    val report = vm.state.value.reports[action]
    return report?.headline
}

@OptIn(ExperimentalCoroutinesApi::class)
class VaultSyncViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun an_export_writes_the_zip_and_reports_it() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway()
            val vm = VaultSyncViewModel(gateway, dispatcher)
            vm.exportTo(VaultUri("doc://out.zip"))
            advanceUntilIdle()
            assertEquals(listOf("export:doc://out.zip"), gateway.calls)
            assertEquals(
                VaultSyncHeadline.Exported,
                headlineOf(vm, VaultSyncAction.Export),
            )
            assertNull(vm.state.value.working)
        }

    @Test
    fun an_import_merges_and_reports_the_counts() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway()
            val vm = VaultSyncViewModel(gateway, dispatcher)
            vm.importFrom(VaultUri("doc://in.zip"))
            advanceUntilIdle()
            assertEquals(listOf("import:doc://in.zip:MERGE"), gateway.calls)
            assertEquals(
                VaultSyncHeadline.Imported(imported = 4, skipped = 1, conflicts = 0),
                headlineOf(vm, VaultSyncAction.Import),
            )
        }

    @Test
    fun a_sync_uses_the_saved_folder_and_reports_the_copies() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway(saved = VaultUri("tree://notes"))
            val vm = VaultSyncViewModel(gateway, dispatcher)
            advanceUntilIdle()
            vm.syncNow()
            advanceUntilIdle()
            assertEquals(listOf("sync:tree://notes"), gateway.calls)
            assertEquals(
                VaultSyncHeadline.Synced(toPhone = 3, toFolder = 2, conflicts = 1),
                headlineOf(vm, VaultSyncAction.Sync),
            )
            val sync = vm.state.value.reports[VaultSyncAction.Sync]
            assertEquals(listOf("c.md"), sync?.conflictPaths)
        }

    @Test
    fun a_sync_without_a_saved_folder_does_nothing() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway()
            val vm = VaultSyncViewModel(gateway, dispatcher)
            advanceUntilIdle()
            vm.syncNow()
            advanceUntilIdle()
            assertEquals(emptyList<String>(), gateway.calls)
        }

    @Test
    fun a_failure_shows_its_problem_and_clears_the_working_state() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway(failWith = VaultSyncProblem.InvalidArchive)
            val vm = VaultSyncViewModel(gateway, dispatcher)
            vm.importFrom(VaultUri("doc://bad.zip"))
            advanceUntilIdle()
            assertEquals(
                VaultSyncHeadline.Failed(VaultSyncProblem.InvalidArchive),
                headlineOf(vm, VaultSyncAction.Import),
            )
            assertNull(vm.state.value.working)
        }

    @Test
    fun a_second_tap_while_an_action_runs_is_ignored() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway()
            val vm = VaultSyncViewModel(gateway, dispatcher)
            vm.exportTo(VaultUri("doc://first.zip"))
            vm.exportTo(VaultUri("doc://second.zip"))
            advanceUntilIdle()
            assertEquals(listOf("export:doc://first.zip"), gateway.calls)
        }

    @Test
    fun choosing_a_folder_saves_it_and_shows_its_name() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway()
            val vm = VaultSyncViewModel(gateway, dispatcher)
            vm.chooseFolder(VaultUri("tree://notes"))
            advanceUntilIdle()
            assertEquals(VaultUri("tree://notes"), vm.state.value.folder)
            assertEquals("Notes", vm.state.value.folderName)
            assertNull(vm.state.value.working)
        }

    @Test
    fun clearing_the_folder_forgets_it() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway(saved = VaultUri("tree://notes"))
            val vm = VaultSyncViewModel(gateway, dispatcher)
            advanceUntilIdle()
            assertEquals(VaultUri("tree://notes"), vm.state.value.folder)
            vm.stopSyncing()
            advanceUntilIdle()
            assertEquals(listOf("clear"), gateway.calls)
            assertNull(vm.state.value.folder)
            assertNull(vm.state.value.folderName)
        }

    @Test
    fun a_saved_folder_is_shown_when_the_screen_opens() =
        runTest(dispatcher) {
            val gateway = FakeVaultSyncGateway(saved = VaultUri("tree://x"))
            val vm = VaultSyncViewModel(gateway, dispatcher)
            advanceUntilIdle()
            assertEquals(VaultUri("tree://x"), vm.state.value.folder)
        }
}
