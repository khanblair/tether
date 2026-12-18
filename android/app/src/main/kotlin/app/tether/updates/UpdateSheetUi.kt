package app.tether.updates

import androidx.annotation.StringRes
import app.tether.R

/** One button on the update sheet: its label and the controller call it makes. */
data class SheetButton(
    @StringRes val label: Int,
    val action: UpdateAction,
)

/**
 * What the update sheet shows for one step. It holds string resource ids and flags only, so a JUnit
 * test can check it without a Context.
 */
@Suppress("LongParameterList")
data class UpdateSheetUi(
    @StringRes val title: Int,
    @StringRes val body: Int? = null,
    @StringRes val problem: Int? = null,
    val primary: SheetButton? = null,
    val quiet: SheetButton? = null,
    val showNotes: Boolean = false,
    val showSize: Boolean = false,
    val showProgress: Boolean = false,
    val showSpinner: Boolean = false,
    val failed: Boolean = false,
)

private val notNow = SheetButton(R.string.updates_not_now_action, UpdateAction.Dismiss)
private val later = SheetButton(R.string.updates_later_action, UpdateAction.Dismiss)

/**
 * Maps the update state to the sheet. Pure: the same state always gives the same sheet. The offer
 * starts the download and the sheet then steps aside, so the person keeps using the app. The sheet
 * opens again at Ready with Restart and Later. The Play build never downloads; it sends the person
 * to Google Play instead.
 */
internal fun updateSheetFor(state: UpdatesUiState): UpdateSheetUi {
    val full = state.installsInApp
    return when (state.phase) {
        UpdatePhase.Downloading -> downloadingSheet()
        UpdatePhase.Ready -> readySheet(full)
        UpdatePhase.NeedsPermission ->
            UpdateSheetUi(
                title = R.string.updates_permission_title,
                body = R.string.updates_permission_body,
                primary = SheetButton(R.string.updates_settings_action, UpdateAction.OpenSettings),
                quiet = later,
                showNotes = true,
            )
        UpdatePhase.Installing ->
            UpdateSheetUi(
                title = R.string.updates_installing_title,
                body = R.string.updates_installing_body,
                quiet = SheetButton(R.string.updates_keep_using_action, UpdateAction.Dismiss),
                showNotes = true,
                showSpinner = true,
            )
        UpdatePhase.Failed -> failedSheet(state)
        else -> offerSheet(full)
    }
}

private fun offerSheet(full: Boolean) =
    UpdateSheetUi(
        title = R.string.updates_available_title,
        body = if (full) R.string.updates_available_body else null,
        primary =
            if (full) {
                SheetButton(R.string.updates_update_action, UpdateAction.Download)
            } else {
                SheetButton(R.string.updates_store_action, UpdateAction.OpenStore)
            },
        quiet = notNow,
        showNotes = true,
        showSize = full,
    )

private fun downloadingSheet() =
    UpdateSheetUi(
        title = R.string.updates_downloading_title,
        body = R.string.updates_downloading_body,
        primary = SheetButton(R.string.updates_keep_using_action, UpdateAction.Dismiss),
        quiet = SheetButton(R.string.updates_cancel_action, UpdateAction.Cancel),
        showProgress = true,
    )

private fun readySheet(full: Boolean) =
    UpdateSheetUi(
        title = R.string.updates_ready_title,
        body = if (full) R.string.updates_restart_body else null,
        primary =
            if (full) {
                SheetButton(R.string.updates_restart_action, UpdateAction.Install)
            } else {
                SheetButton(R.string.updates_store_action, UpdateAction.OpenStore)
            },
        quiet = later,
        showNotes = true,
    )

private fun failedSheet(state: UpdatesUiState): UpdateSheetUi {
    val action = failedPrimary(state)
    return UpdateSheetUi(
        title = R.string.updates_failed_title,
        problem = state.problem?.let { problemText(it) },
        primary = SheetButton(labelFor(action), action),
        quiet = later,
        showNotes = true,
        failed = true,
    )
}
