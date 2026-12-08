package app.tether.updates

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.components.BannerTone
import app.tether.design.components.DialogAction
import app.tether.design.components.InlineBanner
import app.tether.design.components.TetherDialog

/**
 * Shows the update prompt over any screen while [UpdatesUiState.showPrompt] is true. [allowed] is
 * false while the app is locked or the first-run flow is open, so the prompt never covers them.
 * Not now closes it for that version and remembers that, so the next launch stays quiet until a
 * newer release comes out. The Needs attention list and About still show the update.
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
                if (event == Lifecycle.Event.ON_RESUME) controller.onInstallPermissionResult()
            }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }
    if (allowed && state.showPrompt) {
        UpdatePromptDialog(
            state = state,
            onAction = { action -> controller.perform(action) },
            onDismiss = controller::dismissPrompt,
        )
    }
}

/**
 * The update prompt: the version and what changed, with the next step as the one primary button.
 * It follows the same steps as the update card on About (download, install, allow installs, and a
 * failure), because both read [updateCardFor]. Not now closes it. While a download runs the quiet
 * button reads Cancel and stops the download instead.
 */
@Composable
internal fun UpdatePromptDialog(
    state: UpdatesUiState,
    onAction: (UpdateAction) -> Unit,
    onDismiss: () -> Unit,
) {
    val card = updateCardFor(state)
    val quiet =
        if (card.secondary == UpdateAction.Cancel) {
            DialogAction(stringResource(R.string.updates_cancel_action)) {
                onAction(UpdateAction.Cancel)
            }
        } else {
            DialogAction(stringResource(R.string.updates_not_now_action), onClick = onDismiss)
        }
    TetherDialog(
        title = titleText(state, card.title),
        subtitle = stringResource(R.string.updates_prompt_current, state.currentVersion),
        onDismiss = onDismiss,
        confirm =
            card.primary?.let { action ->
                DialogAction(stringResource(labelFor(action))) { onAction(action) }
            },
        dismiss = quiet,
    ) {
        PromptBody(state = state, card = card)
    }
}

@Composable
private fun PromptBody(
    state: UpdatesUiState,
    card: UpdateCardUi,
) {
    if (card.failed) {
        InlineBanner(
            text = stringResource(card.problem ?: card.title),
            tone = BannerTone.Danger,
        )
    } else {
        card.body?.let { BodyText(text = bodyText(state, it)) }
    }
    if (card.showProgress) ProgressRow(state)
    if (card.showSpinner) SpinnerRow()
    if (card.showSize) SizeText(state)
    if (card.showNotes) state.release?.let { ReleaseNotes(notes = it.notes) }
}
