package app.tether.storage.reset

import app.tether.storage.DeleteFiles
import app.tether.storage.DeleteProjectResult
import app.tether.storage.FakeStorageGateway
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageFreed
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineScope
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
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

private const val CORE_BYTES = 100L
private const val FOLDER_BYTES = 40L

private val PRIVATE_PROJECT =
    ProjectStorage("private-1", "Notes", 10L, 1L, 1L, inPrivateStorage = true)
private val SHARED_PROJECT =
    ProjectStorage("shared-1", "Shared app", 500L, 2L, 5L, inPrivateStorage = false)
private val SECOND_SHARED_PROJECT =
    ProjectStorage("shared-2", "Site", 70L, 1L, 2L, inPrivateStorage = false)

/**
 * A gateway over the in-memory fake that logs the deletes and the reset into [log], so the order
 * can be checked, and fails project deletes while [deleteFailure] is set.
 */
private class FoldersGateway(
    val fake: FakeStorageGateway,
    private val log: MutableList<String>,
) : StorageGateway by fake {
    var deleteFailure: StorageFailure? = null
    var resetFailure: StorageFailure? = null

    override fun deleteProject(
        projectId: String,
        files: DeleteFiles,
    ): DeleteProjectResult {
        log += "delete:$projectId:$files"
        deleteFailure?.let { throw StorageFailureException(it) }
        return fake.deleteProject(projectId, files)
    }

    override fun resetAllData(): StorageFreed {
        log += "gateway"
        resetFailure?.let { throw StorageFailureException(it) }
        return StorageFreed(CORE_BYTES, 1L)
    }
}

private fun foldersGateway(log: MutableList<String>): FoldersGateway =
    FoldersGateway(
        FakeStorageGateway(
            projects = listOf(PRIVATE_PROJECT, SHARED_PROJECT, SECOND_SHARED_PROJECT),
            deleteResult = DeleteProjectResult(filesBytesFreed = FOLDER_BYTES, blobBytesFreed = 0L),
        ),
        log,
    )

private fun resetOver(
    gateway: StorageGateway,
    log: MutableList<String>,
    scope: CoroutineScope,
): AppDataReset =
    AppDataReset(
        gateway = gateway,
        cache = CacheCleaner { 0L },
        preferences = PreferencesCleaner { 0L },
        keystore = KeystoreCleaner { true },
        linux = LinuxStopper { log += "linux" },
        exit = ProcessExit { log += "exit" },
        scope = scope,
    )

@OptIn(ExperimentalCoroutinesApi::class)
class OutsideFoldersAppDataResetTest {
    @Test
    fun listsOnlyTheProjectsWhoseFilesAreOutsidePrivateStorage() =
        runTest {
            val reset = resetOver(foldersGateway(mutableListOf()), mutableListOf(), this)

            assertEquals(
                listOf(
                    OutsideFolder("shared-1", "Shared app", 500L),
                    OutsideFolder("shared-2", "Site", 70L),
                ),
                reset.outsideFolders(),
            )
        }

    @Test
    fun chosenFoldersAreDeletedWithTheirFilesBeforeTheAppData() =
        runTest {
            val log = mutableListOf<String>()
            val reset = resetOver(foldersGateway(log), log, this)

            val result = reset.reset(listOf("shared-1", "shared-2"))
            advanceUntilIdle()

            assertEquals(
                listOf(
                    "linux",
                    "delete:shared-1:Delete",
                    "delete:shared-2:Delete",
                    "gateway",
                    "exit",
                ),
                log,
            )
            val freed = CORE_BYTES + 2 * FOLDER_BYTES
            assertEquals(ResetResult.Done(bytesFreed = freed, keystoreCleared = true), result)
        }

    @Test
    fun noFolderIsDeletedWhenNoneIsChosen() =
        runTest {
            val log = mutableListOf<String>()
            val gateway = foldersGateway(log)

            resetOver(gateway, log, this).reset()
            advanceUntilIdle()

            assertFalse(log.any { it.startsWith("delete:") })
            assertTrue(gateway.fake.projects.any { it.projectId == "shared-1" })
        }

    @Test
    fun aFolderThatCannotBeDeletedStopsTheResetBeforeTheAppData() =
        runTest {
            val log = mutableListOf<String>()
            val gateway = foldersGateway(log).apply { deleteFailure = StorageFailure.Busy }
            val reset = resetOver(gateway, log, this)

            val result = reset.reset(listOf("shared-1", "shared-2"))
            advanceUntilIdle()

            assertEquals(ResetResult.Failed(StorageFailure.Busy), result)
            assertEquals(listOf("linux", "delete:shared-1:Delete"), log)

            gateway.deleteFailure = null
            assertTrue(reset.reset(listOf("shared-1")) is ResetResult.Done)
        }

    @Test
    fun aFolderThatIsAlreadyGoneDoesNotStopTheReset() =
        runTest {
            val log = mutableListOf<String>()
            val gateway = foldersGateway(log).apply { deleteFailure = StorageFailure.NotFound }

            val result = resetOver(gateway, log, this).reset(listOf("gone-1"))
            advanceUntilIdle()

            assertTrue(result is ResetResult.Done)
            assertTrue(log.contains("gateway"))
        }
}

@OptIn(ExperimentalCoroutinesApi::class)
class OutsideFoldersResetViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @Before
    fun setUp() = Dispatchers.setMain(dispatcher)

    @After
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun theSheetReadsTheFoldersAndTheSwitchStartsOff() =
        runTest(dispatcher) {
            val viewModel = viewModelOver(foldersGateway(mutableListOf()), mutableListOf())

            viewModel.loadFolders()
            advanceUntilIdle()

            assertEquals(2, viewModel.state.value.folders.size)
            assertFalse(viewModel.state.value.deleteFolders)
        }

    @Test
    fun theSwitchStaysOffWhenThereAreNoFolders() =
        runTest(dispatcher) {
            val gateway = foldersGateway(mutableListOf())
            gateway.fake.projects = listOf(PRIVATE_PROJECT)
            val viewModel = viewModelOver(gateway, mutableListOf())

            viewModel.loadFolders()
            advanceUntilIdle()
            viewModel.setDeleteFolders(true)

            val state = viewModel.state.value
            assertTrue(state.folders.isEmpty())
            assertFalse(state.deleteFolders)
        }

    @Test
    fun confirmKeepsTheFoldersWhileTheSwitchIsOff() =
        runTest(dispatcher) {
            val log = mutableListOf<String>()
            val viewModel = viewModelOver(foldersGateway(log), log)
            viewModel.loadFolders()
            advanceUntilIdle()

            viewModel.confirm()
            advanceUntilIdle()

            assertFalse(log.any { it.startsWith("delete:") })
            assertTrue(viewModel.state.value.closing)
        }

    @Test
    fun confirmDeletesTheFoldersWhileTheSwitchIsOn() =
        runTest(dispatcher) {
            val log = mutableListOf<String>()
            val viewModel = viewModelOver(foldersGateway(log), log)
            viewModel.loadFolders()
            advanceUntilIdle()

            viewModel.setDeleteFolders(true)
            viewModel.confirm()
            advanceUntilIdle()

            assertEquals(
                listOf("delete:shared-1:Delete", "delete:shared-2:Delete", "gateway"),
                log.filterNot { it == "linux" || it == "exit" },
            )
            assertTrue(viewModel.state.value.closing)
        }

    @Test
    fun aFailedFolderDeleteShowsFailureKeepsTheChoiceAndReadsTheFoldersAgain() =
        runTest(dispatcher) {
            val log = mutableListOf<String>()
            val gateway = foldersGateway(log).apply { deleteFailure = StorageFailure.Busy }
            val viewModel = viewModelOver(gateway, log)
            viewModel.loadFolders()
            advanceUntilIdle()
            viewModel.setDeleteFolders(true)

            viewModel.confirm()
            advanceUntilIdle()

            val state = viewModel.state.value
            assertTrue(state.failed)
            assertFalse(state.busy)
            assertTrue(state.deleteFolders)
            assertEquals(2, state.folders.size)
        }

    @Test
    fun theSwitchStartsOffAgainEachTimeTheSheetOpens() =
        runTest(dispatcher) {
            val viewModel = viewModelOver(foldersGateway(mutableListOf()), mutableListOf())
            viewModel.loadFolders()
            advanceUntilIdle()
            viewModel.setDeleteFolders(true)
            assertTrue(viewModel.state.value.deleteFolders)

            viewModel.loadFolders()
            advanceUntilIdle()

            assertFalse(viewModel.state.value.deleteFolders)
        }

    @Test
    fun aFailureAfterTheFoldersWereDeletedStillSaysFoldersWereTried() =
        runTest(dispatcher) {
            val log = mutableListOf<String>()
            val gateway = foldersGateway(log).apply { resetFailure = StorageFailure.Other }
            val viewModel = viewModelOver(gateway, log)
            viewModel.loadFolders()
            advanceUntilIdle()
            viewModel.setDeleteFolders(true)

            viewModel.confirm()
            advanceUntilIdle()

            val state = viewModel.state.value
            assertTrue(state.failed)
            assertTrue(state.foldersTried)
            assertTrue(state.folders.isEmpty())
            assertFalse(state.deleteFolders)
        }

    private fun TestScope.viewModelOver(
        gateway: StorageGateway,
        log: MutableList<String>,
    ): ResetViewModel =
        ResetViewModel(
            reset = resetOver(gateway, log, backgroundScope),
            io = dispatcher,
        )
}
