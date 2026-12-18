package app.tether.updates

import app.tether.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateSheetUiTest {
    private val sample = ReleaseSummary("0.0.3", "Notes", "2026-12-18T08:00:00Z", 1_000L)

    private fun state(
        phase: UpdatePhase,
        full: Boolean = true,
        apkPath: String? = null,
        problem: UpdateProblem? = null,
    ) = UpdatesUiState(
        currentVersion = "0.0.2",
        installsInApp = full,
        phase = phase,
        release = sample,
        apkPath = apkPath,
        problem = problem,
    )

    @Test
    fun theOfferStartsTheDownloadInTheBackground() {
        val sheet = updateSheetFor(state(UpdatePhase.Available))
        assertEquals(R.string.updates_available_title, sheet.title)
        assertEquals(R.string.updates_available_body, sheet.body)
        assertEquals(
            SheetButton(R.string.updates_update_action, UpdateAction.Download),
            sheet.primary,
        )
        assertEquals(
            SheetButton(R.string.updates_not_now_action, UpdateAction.Dismiss),
            sheet.quiet,
        )
        assertTrue(sheet.showNotes)
        assertTrue(sheet.showSize)
    }

    @Test
    fun thePlayBuildOffersTheStoreAndNoDownload() {
        val offer = updateSheetFor(state(UpdatePhase.Available, full = false))
        assertEquals(
            SheetButton(R.string.updates_store_action, UpdateAction.OpenStore),
            offer.primary,
        )
        assertNull(offer.body)
        assertFalse(offer.showSize)
        val ready = updateSheetFor(state(UpdatePhase.Ready, full = false))
        assertEquals(UpdateAction.OpenStore, ready.primary?.action)
        assertNull(ready.body)
    }

    @Test
    fun theDownloadSheetLetsThePersonKeepUsingTheAppOrCancel() {
        val sheet = updateSheetFor(state(UpdatePhase.Downloading))
        assertEquals(R.string.updates_downloading_title, sheet.title)
        assertEquals(R.string.updates_downloading_body, sheet.body)
        assertEquals(
            SheetButton(R.string.updates_keep_using_action, UpdateAction.Dismiss),
            sheet.primary,
        )
        assertEquals(SheetButton(R.string.updates_cancel_action, UpdateAction.Cancel), sheet.quiet)
        assertTrue(sheet.showProgress)
        assertFalse(sheet.showNotes)
    }

    @Test
    fun whenTheUpdateIsReadyThePersonChoosesRestartOrLater() {
        val sheet = updateSheetFor(state(UpdatePhase.Ready, apkPath = "/files/a.apk"))
        assertEquals(R.string.updates_ready_title, sheet.title)
        assertEquals(R.string.updates_restart_body, sheet.body)
        assertEquals(
            SheetButton(R.string.updates_restart_action, UpdateAction.Install),
            sheet.primary,
        )
        assertEquals(SheetButton(R.string.updates_later_action, UpdateAction.Dismiss), sheet.quiet)
        assertTrue(sheet.showNotes)
    }

    @Test
    fun allowingInstallsAndInstallingKeepTheirOwnWording() {
        val permission = updateSheetFor(state(UpdatePhase.NeedsPermission))
        assertEquals(UpdateAction.OpenSettings, permission.primary?.action)
        assertEquals(R.string.updates_permission_body, permission.body)
        val installing = updateSheetFor(state(UpdatePhase.Installing))
        assertNull(installing.primary)
        assertTrue(installing.showSpinner)
        assertEquals(UpdateAction.Dismiss, installing.quiet?.action)
    }

    @Test
    fun aFailureShowsItsProblemAndTheRightRetry() {
        val withFile =
            updateSheetFor(
                state(
                    UpdatePhase.Failed,
                    apkPath = "/f.apk",
                    problem = UpdateProblem.InstallDeclined,
                ),
            )
        assertTrue(withFile.failed)
        assertEquals(R.string.updates_problem_install_declined, withFile.problem)
        assertEquals(UpdateAction.Install, withFile.primary?.action)
        val withoutFile = updateSheetFor(state(UpdatePhase.Failed, problem = UpdateProblem.Network))
        assertEquals(UpdateAction.Download, withoutFile.primary?.action)
        assertEquals(UpdateAction.Dismiss, withoutFile.quiet?.action)
    }

    @Test
    fun everyStepThatShowsASheetHasATitleAndAWayOut() {
        listOf(
            UpdatePhase.Available,
            UpdatePhase.Downloading,
            UpdatePhase.Ready,
            UpdatePhase.NeedsPermission,
            UpdatePhase.Installing,
            UpdatePhase.Failed,
        ).forEach { phase ->
            val sheet = updateSheetFor(state(phase, problem = UpdateProblem.Network))
            assertTrue(phase.name, sheet.title != 0)
            assertTrue(phase.name, sheet.primary != null || sheet.quiet != null)
        }
    }
}
