package app.tether.updates

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * Shows the update sheet over any screen while [UpdatesUiState.showPrompt] is true. [allowed] is
 * false while the app is locked or the first-run flow is open, so the sheet never covers them.
 * Update at the offer starts the download in the background and the sheet steps aside, so the
 * person keeps using the app. When the update is ready the sheet opens again with Restart and
 * Later. Not now at the offer closes it for that version, and the app remembers that, so the next
 * launch stays quiet until a newer release comes out. The Needs attention list and About still
 * show the update. Each time the app comes to the front it also checks for a release when a check
 * is due, and it lets the controller continue after the Android screen that allows installs.
 */
@Composable
internal fun UpdatePromptHost(
    controller: UpdatesController,
    allowed: Boolean,
) {
    val state by controller.state.collectAsStateWithLifecycle()
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner, controller) {
        val observer =
            LifecycleEventObserver { _, event ->
                if (event == Lifecycle.Event.ON_RESUME) {
                    controller.onInstallPermissionResult()
                    controller.checkIfDue()
                }
            }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }
    if (allowed && state.showPrompt) {
        UpdateSheet(
            state = state,
            onAction = { action -> controller.perform(action) },
            onDismiss = controller::dismissPrompt,
        )
    }
}

/**
 * The update sheet: the version and what changed, with the next step as the one primary button and
 * a quiet way out. A swipe down, a tap outside, or Back calls [onDismiss], which never cancels a
 * download. It follows [updateSheetFor] for every step: the offer, the download in the
 * background, Restart and Later, allowing installs, and a failure.
 */
@Composable
internal fun UpdateSheet(
    state: UpdatesUiState,
    onAction: (UpdateAction) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheet = updateSheetFor(state)
    TetherSheet(title = titleText(state, sheet.title), onDismiss = onDismiss) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            Text(
                text = stringResource(R.string.updates_prompt_current, state.currentVersion),
                style = TetherTheme.monoLabel,
                color = TetherTheme.colors.text2,
            )
            SheetBody(state = state, sheet = sheet)
            SheetButtons(sheet = sheet, onAction = onAction)
        }
    }
}

@Composable
private fun ColumnScope.SheetBody(
    state: UpdatesUiState,
    sheet: UpdateSheetUi,
) {
    if (sheet.failed) {
        InlineBanner(
            text = stringResource(sheet.problem ?: sheet.title),
            tone = BannerTone.Danger,
        )
    } else {
        sheet.body?.let { BodyText(text = stringResource(it)) }
    }
    if (sheet.showProgress) ProgressRow(state)
    if (sheet.showSpinner) SpinnerRow()
    if (sheet.showSize) SizeText(state)
    if (sheet.showNotes) {
        state.release?.let { ReleaseNotes(notes = it.notes, maxHeight = TetherSize.notesMax) }
    }
}

@Composable
private fun SheetButtons(
    sheet: UpdateSheetUi,
    onAction: (UpdateAction) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        sheet.primary?.let { button ->
            PrimaryButton(
                label = stringResource(button.label),
                onClick = { onAction(button.action) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
        sheet.quiet?.let { button ->
            TetherTextButton(
                label = stringResource(button.label),
                onClick = { onAction(button.action) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
