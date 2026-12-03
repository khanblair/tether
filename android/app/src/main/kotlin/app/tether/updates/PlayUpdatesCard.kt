package app.tether.updates

import androidx.compose.runtime.Composable
import app.tether.R

/** The Play flavor's update message and store action. */
@Composable
internal fun PlayUpdatesCard(
    state: UpdatesUiState,
    onOpenStore: () -> Unit,
) {
    UpdateCard(
        state = state,
        card =
            UpdateCardUi(
                title = R.string.updates_play_title,
                body = R.string.updates_play_body,
                primary = UpdateAction.OpenStore,
            ),
        onAction = { onOpenStore() },
    )
}
