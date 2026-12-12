package app.tether.preview

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.Copy
import app.tether.design.EllipsisVertical
import app.tether.design.TetherIcons
import app.tether.design.TetherInputIcons
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherPopoverDivider
import app.tether.design.components.TetherPopoverItem
import app.tether.design.components.TetherPopoverMenu
import app.tether.messages.AppMessages
import app.tether.settings.github.copyToClipboard

/**
 * The extra actions of a preview, shown in its three-dots menu. A null action leaves its item
 * out, and a menu with no actions shows no button. [address] is the server address that
 * [onCopyAddress] copies, shown under its label.
 */
@Immutable
data class PreviewMenu(
    val address: String? = null,
    val onCopyAddress: (() -> Unit)? = null,
    val onCopyPath: (() -> Unit)? = null,
    val onStopServer: (() -> Unit)? = null,
) {
    /** True when there is nothing to show, so the screen leaves the button out. */
    val isEmpty: Boolean
        get() = onCopyAddress == null && onCopyPath == null && onStopServer == null
}

/** The three-dots button and its menu. Stop server comes last, after a divider. */
@Composable
internal fun PreviewMenuButton(menu: PreviewMenu) {
    if (menu.isEmpty) return
    var open by remember { mutableStateOf(false) }

    fun choose(action: () -> Unit) {
        open = false
        action()
    }
    Box {
        TetherIconButton(
            icon = TetherIcons.EllipsisVertical,
            contentDescription = stringResource(R.string.preview_menu),
            onClick = { open = true },
        )
        TetherPopoverMenu(expanded = open, onDismiss = { open = false }) {
            menu.onCopyAddress?.let { copy ->
                TetherPopoverItem(
                    label = stringResource(R.string.preview_copy_address),
                    supportingText = menu.address,
                    icon = TetherIcons.Copy,
                    onClick = { choose(copy) },
                )
            }
            menu.onCopyPath?.let { copy ->
                TetherPopoverItem(
                    label = stringResource(R.string.preview_copy_path),
                    icon = TetherIcons.Copy,
                    onClick = { choose(copy) },
                )
            }
            menu.onStopServer?.let { stop ->
                if (menu.onCopyAddress != null || menu.onCopyPath != null) TetherPopoverDivider()
                TetherPopoverItem(
                    label = stringResource(R.string.preview_stop_server),
                    icon = TetherInputIcons.Square,
                    danger = true,
                    onClick = { choose(stop) },
                )
            }
        }
    }
}

/**
 * The menu of one preview. Copying an address or a path puts it on the clipboard and says so.
 * [onStopServer] is null when there is no running server to stop.
 */
@Composable
internal fun previewMenu(
    messages: AppMessages,
    address: String? = null,
    path: String? = null,
    onStopServer: (() -> Unit)? = null,
): PreviewMenu {
    val context = LocalContext.current
    val addressCopied = stringResource(R.string.preview_address_copied)
    val pathCopied = stringResource(R.string.preview_path_copied)
    return PreviewMenu(
        address = address,
        onCopyAddress =
            address?.let { value ->
                {
                    copyToClipboard(context, value)
                    messages.show(addressCopied)
                }
            },
        onCopyPath =
            path?.let { value ->
                {
                    copyToClipboard(context, value)
                    messages.show(pathCopied)
                }
            },
        onStopServer = onStopServer,
    )
}
