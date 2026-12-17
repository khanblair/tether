package app.tether.artifacts.viewer

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.Code
import app.tether.design.EllipsisVertical
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherPopoverItem
import app.tether.design.components.TetherPopoverMenu

/**
 * The icons of the viewer header: Preview and Source, which work like tabs. The chosen one sits on
 * a neutral pill.
 */
@Composable
internal fun RowScope.ViewerModeActions(
    selected: ViewerTab,
    onSelect: (ViewerTab) -> Unit,
) {
    ModeButton(
        icon = TetherIcons.Eye,
        label = stringResource(R.string.artifact_viewer_tab_preview),
        isSelected = selected == ViewerTab.Preview,
        onClick = { onSelect(ViewerTab.Preview) },
    )
    ModeButton(
        icon = TetherIcons.Code,
        label = stringResource(R.string.artifact_viewer_tab_source),
        isSelected = selected == ViewerTab.Source,
        onClick = { onSelect(ViewerTab.Source) },
    )
}

@Composable
private fun ModeButton(
    icon: ImageVector,
    label: String,
    isSelected: Boolean,
    onClick: () -> Unit,
) {
    val colors = TetherTheme.colors
    TetherIconButton(
        icon = icon,
        contentDescription = label,
        onClick = onClick,
        modifier =
            Modifier
                .background(if (isSelected) colors.surfaceSunken else colors.bg, CircleShape)
                .semantics {
                    selected = isSelected
                    role = Role.Tab
                },
        tint = if (isSelected) colors.text else colors.text2,
    )
}

/**
 * The three-dots menu. Copy, Export, and Versions are always there. Reload shows the newest version
 * and draws the preview again; it is hidden while editing, so a draft is never dropped. Edit shows
 * only on the newest version and not while editing. Open session shows only when the artifact has
 * a session.
 */
@Composable
internal fun RowScope.ViewerMenu(
    state: ViewerState,
    handlers: ViewerHandlers,
    onCopy: () -> Unit,
    onVersions: () -> Unit,
    onReload: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }

    fun choose(action: () -> Unit) {
        menuOpen = false
        action()
    }
    Box {
        TetherIconButton(
            icon = TetherIcons.EllipsisVertical,
            contentDescription = stringResource(R.string.artifact_viewer_menu_description),
            onClick = { menuOpen = true },
        )
        TetherPopoverMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_copy),
                onClick = { choose(onCopy) },
            )
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_export),
                onClick = { choose(handlers.onExport) },
            )
            TetherPopoverItem(
                label = stringResource(R.string.artifact_viewer_versions),
                onClick = { choose(onVersions) },
            )
            if (!state.editing) {
                TetherPopoverItem(
                    label = stringResource(R.string.artifact_viewer_reload),
                    onClick = { choose(onReload) },
                )
            }
            if (state.canEdit && !state.editing) {
                TetherPopoverItem(
                    label = stringResource(R.string.artifact_viewer_edit),
                    onClick = { choose(handlers.onEdit) },
                )
            }
            val session = state.artifact?.sourceSessionId
            if (session != null) {
                TetherPopoverItem(
                    label = stringResource(R.string.artifact_viewer_open_session),
                    onClick = { choose { handlers.onOpenSession(session) } },
                )
            }
        }
    }
}
