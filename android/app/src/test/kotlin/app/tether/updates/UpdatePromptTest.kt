package app.tether.updates

import app.tether.core.generated.UpdateCheckView
import app.tether.core.generated.UpdaterException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val HOUR_MS = 60L * 60L * 1000L

private fun state(
    phase: UpdatePhase,
    version: String? = "0.0.3",
    dismissed: String? = null,
    banner: Boolean = true,
) = UpdatesUiState(
    currentVersion = "0.0.2",
    installsInApp = true,
    showUpdateBanner = banner,
    phase = phase,
    release = version?.let { ReleaseSummary(it, "Notes", "2026-12-08", 1_000L) },
    promptDismissedVersion = dismissed,
)

class UpdatePromptStateTest {
    @Test
    fun theStepsThatCanShowAReleaseShowThePrompt() {
        val shown =
            listOf(
                UpdatePhase.Available,
                UpdatePhase.Downloading,
                UpdatePhase.Ready,
                UpdatePhase.NeedsPermission,
                UpdatePhase.Installing,
                UpdatePhase.Failed,
            )
        shown.forEach { assertTrue(it.name, state(it).showPrompt) }
    }

    @Test
    fun theStepsThatEndOrHaveNothingToNameShowNoPrompt() {
        val hidden =
            listOf(
                UpdatePhase.Idle,
                UpdatePhase.Checking,
                UpdatePhase.UpToDate,
                UpdatePhase.Installed,
            )
        hidden.forEach { assertFalse(it.name, state(it).showPrompt) }
    }

    @Test
    fun aKnownVersionWithoutItsNotesShowsNoPrompt() {
        val known = state(UpdatePhase.Available, version = null).copy(knownNewerVersion = "0.0.3")
        assertFalse(known.showPrompt)
    }

    @Test
    fun aClosedPromptStaysClosedForThatVersionOnly() {
        assertFalse(state(UpdatePhase.Available, dismissed = "0.0.3").showPrompt)
        assertTrue(state(UpdatePhase.Available, version = "0.0.4", dismissed = "0.0.3").showPrompt)
    }

    @Test
    fun aPolicyWithoutABannerShowsNoPrompt() {
        assertFalse(state(UpdatePhase.Available, banner = false).showPrompt)
    }

    @Test
    fun aHiddenStepHidesItsOwnSheetOnly() {
        val hidden =
            state(
                UpdatePhase.Downloading,
            ).copy(promptHiddenPhase = UpdatePhase.Downloading)
        assertFalse(hidden.showPrompt)
        assertTrue(hidden.copy(phase = UpdatePhase.Ready).showPrompt)
        assertTrue(hidden.copy(phase = UpdatePhase.Failed).showPrompt)
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class UpdatePromptControllerTest {
    private val gateway = FakeUpdateGateway()
    private val store = FakeUpdateStore()
    private var now = 100L * HOUR_MS

    private fun TestScope.controller(
        isDebuggable: Boolean = false,
        installer: FakeUpdateInstaller = FakeUpdateInstaller(),
    ) = UpdatesController(
        gateway = gateway,
        installer = installer,
        store = store,
        currentVersion = "0.0.2",
        scope = this,
        io = StandardTestDispatcher(testScheduler),
        clock = { now },
        isDebuggable = isDebuggable,
    )

    @Test
    fun theCheckAtStartOpensThePromptForANewerRelease() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.restore()
            c.checkIfDue()
            advanceUntilIdle()
            assertTrue(c.state.value.showPrompt)
        }

    @Test
    fun notNowClosesThePromptAndRemembersTheVersion() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.checkNow()
            advanceUntilIdle()
            c.dismissPrompt()
            advanceUntilIdle()
            assertFalse(c.state.value.showPrompt)
            assertEquals("0.0.3", store.dismissed)
            assertTrue(c.state.value.updateAvailable)
        }

    @Test
    fun aVersionClosedInAnEarlierLaunchStaysClosed() =
        runTest {
            store.dismissed = "0.0.3"
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.restore()
            c.checkIfDue()
            advanceUntilIdle()
            assertFalse(c.state.value.showPrompt)
            assertTrue(c.state.value.updateAvailable)
        }

    @Test
    fun aDevelopmentBuildShowsThePromptOnlyForAPreview() =
        runTest {
            val c = controller(isDebuggable = true)
            c.restore()
            c.checkIfDue()
            advanceUntilIdle()
            assertFalse(c.state.value.showPrompt)
            c.previewPrompt(previewRelease)
            assertTrue(c.state.value.showPrompt)
            assertEquals(UpdatePhase.Available, c.state.value.phase)
            assertEquals(
                previewRelease.version,
                c.state.value.release
                    ?.version,
            )
            assertTrue(gateway.calls.isEmpty())
        }

    @Test
    fun aNormalBuildIgnoresAPreview() =
        runTest {
            val c = controller()
            c.previewPrompt(previewRelease)
            assertFalse(c.state.value.showPrompt)
            assertNull(c.state.value.release)
        }

    @Test
    fun notNowWithoutAReleaseDoesNothing() =
        runTest {
            val c = controller()
            c.dismissPrompt()
            advanceUntilIdle()
            assertNull(store.dismissed)
        }

    @Test
    fun aNewerVersionFromAnEarlierLaunchOpensThePromptBeforeTheTimerIsDue() =
        runTest {
            store.last = now - HOUR_MS
            store.available = "0.0.3"
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.restore()
            c.checkIfDue()
            advanceUntilIdle()
            assertEquals(1, gateway.calls.size)
            assertTrue(c.state.value.showPrompt)
            c.checkIfDue()
            advanceUntilIdle()
            assertEquals(1, gateway.calls.size)
        }

    @Test
    fun aKnownVersionThePersonClosedDoesNotForceACheck() =
        runTest {
            store.last = now - HOUR_MS
            store.available = "0.0.3"
            store.dismissed = "0.0.3"
            val c = controller()
            c.restore()
            c.checkIfDue()
            advanceUntilIdle()
            assertTrue(gateway.calls.isEmpty())
            assertTrue(c.state.value.updateAvailable)
        }

    @Test
    fun theSheetStepsAsideAsSoonAsTheDownloadStartsAndComesBackWhenItIsReady() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.checkNow()
            advanceUntilIdle()
            assertTrue(c.state.value.showPrompt)
            var shownDuring: Boolean? = null
            gateway.onDownload = { shownDuring = c.state.value.showPrompt }
            c.download()
            assertFalse(c.state.value.showPrompt)
            advanceUntilIdle()
            assertEquals(false, shownDuring)
            assertNull(store.dismissed)
            assertEquals(UpdatePhase.Ready, c.state.value.phase)
            assertTrue(c.state.value.showPrompt)
        }

    @Test
    fun aFailedBackgroundDownloadOpensTheSheetAgain() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.checkNow()
            advanceUntilIdle()
            gateway.failNext = UpdaterException.Network()
            c.download()
            advanceUntilIdle()
            assertEquals(UpdatePhase.Failed, c.state.value.phase)
            assertTrue(c.state.value.showPrompt)
        }

    @Test
    fun aCancelledDownloadDoesNotOpenTheOfferOverTheScreenThatCancelledIt() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller()
            c.checkNow()
            advanceUntilIdle()
            gateway.failNext = UpdaterException.Cancelled()
            c.download()
            advanceUntilIdle()
            assertEquals(UpdatePhase.Available, c.state.value.phase)
            assertFalse(c.state.value.showPrompt)
            assertNull(store.dismissed)
        }

    @Test
    fun laterAtReadyHidesTheSheetForNowAndSavesNothing() =
        runTest {
            gateway.checkResult = UpdateCheckView.Available(releaseView())
            val c = controller(installer = FakeUpdateInstaller().apply { canInstall = false })
            c.checkNow()
            advanceUntilIdle()
            c.download()
            advanceUntilIdle()
            c.dismissPrompt()
            advanceUntilIdle()
            assertEquals(UpdatePhase.Ready, c.state.value.phase)
            assertFalse(c.state.value.showPrompt)
            assertNull(store.dismissed)
            c.install()
            assertEquals(UpdatePhase.NeedsPermission, c.state.value.phase)
            assertTrue(c.state.value.showPrompt)
        }
}
