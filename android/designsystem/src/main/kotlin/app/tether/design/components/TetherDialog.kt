package app.tether.design.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherElevation
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherRatio
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * A modal dialog for one decision that cannot wait for a screen: a [title], an optional [subtitle]
 * under it, and [content] that scrolls when it is taller than the dialog. The title and the
 * buttons stay in view. [confirm] is the one primary action and [dismiss] the quiet way out; each
 * is optional. Back, a tap outside (unless [dismissOnTapOutside] is false), and no button at all
 * call [onDismiss]. The dialog never grows past [TetherRatio.dialogMax] of the window height or
 * [TetherSize.dialogMax] of width, so it holds at 200% text size. Use a sheet for a form or a
 * long list, and a dialog only for an interruption that asks for one answer.
 */
@Composable
fun TetherDialog(
    title: String,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    confirm: DialogAction? = null,
    dismiss: DialogAction? = null,
    dismissOnTapOutside: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties =
            DialogProperties(
                dismissOnClickOutside = dismissOnTapOutside,
                usePlatformDefaultWidth = false,
            ),
    ) {
        val maxHeight = LocalConfiguration.current.screenHeightDp.dp * TetherRatio.dialogMax
        Surface(
            modifier =
                modifier
                    .padding(horizontal = TetherSpace.space4)
                    .widthIn(max = TetherSize.dialogMax)
                    .fillMaxWidth()
                    .heightIn(max = maxHeight),
            shape = RoundedCornerShape(TetherRadius.lg),
            color = TetherTheme.colors.surfaceRaised,
            shadowElevation = TetherElevation.level3,
        ) {
            Column(
                modifier = Modifier.padding(TetherSpace.space5),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                DialogHeader(title = title, subtitle = subtitle)
                Column(
                    modifier =
                        Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
                    content = content,
                )
                if (confirm != null || dismiss != null) DialogActions(confirm, dismiss)
            }
        }
    }
}

@Composable
private fun DialogHeader(
    title: String,
    subtitle: String?,
) {
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = TetherTheme.colors.text,
            modifier = Modifier.semantics { heading() },
        )
        if (subtitle != null) {
            Text(
                text = subtitle,
                style = TetherTheme.monoLabel,
                color = TetherTheme.colors.text2,
            )
        }
    }
}

@Composable
private fun DialogActions(
    confirm: DialogAction?,
    dismiss: DialogAction?,
) {
    FlowRow(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2, Alignment.End),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        if (dismiss != null) {
            TetherTextButton(
                label = dismiss.label,
                onClick = dismiss.onClick,
                enabled = dismiss.enabled,
            )
        }
        if (confirm != null) {
            PrimaryButton(
                label = confirm.label,
                onClick = confirm.onClick,
                enabled = confirm.enabled,
            )
        }
    }
}
