package app.tether.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSpace
import app.tether.session.SessionMode
import app.tether.session.SessionSettingsRows

/** The title of the start menu: "New chat", or "New session" for a project. */
internal fun homeMenuTitleRes(isChat: Boolean): Int =
    if (isChat) R.string.home_menu_title_chat else R.string.home_menu_title_project

/** The note under the mode list on the start menu, which says the pick is for the next session. */
internal val HOME_MODE_SCOPE_RES = R.string.home_mode_scope

/**
 * The start menu on Home. It holds the same Permission mode and Model rows as the session menu, so
 * a person can pick them for the next chat or project session before sending. The pick is not
 * saved as a default. [modelLabel] is blank while the model is unknown.
 */
@Composable
internal fun HomeMenuSheet(
    title: String,
    mode: SessionMode,
    modelLabel: String,
    onMode: () -> Unit,
    onModel: () -> Unit,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = title, onDismiss = onDismiss) {
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            ListGroup {
                SessionSettingsRows(
                    mode = mode,
                    modelLabel = modelLabel,
                    onMode = onMode,
                    onModel = onModel,
                )
            }
            Text(
                text = stringResource(R.string.home_menu_hint),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text3,
            )
        }
    }
}
