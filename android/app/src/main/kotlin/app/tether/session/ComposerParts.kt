package app.tether.session

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.TetherIconButton
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

// The frame and the row layout of the composer, apart from Composer.kt, which holds the state.

/** The plus rows that work before a session exists: images, and files with their reason. */
private val HOME_PLUS_ROWS = listOf(PlusRow.PHOTO, PlusRow.CAMERA, PlusRow.FILE)

/** The placeholder: Home has no commands or file mentions, so its hint names a task instead. */
internal fun composerHintRes(sessionControls: Boolean): Int =
    if (sessionControls) R.string.composer_hint else R.string.composer_hint_start

/**
 * The rounded input box, like a field in a chat app: a surface whose corner radius is half its
 * one-line height, so one line is a pill like the chips above it, and a taller box keeps the same
 * soft corner. The input line turns to the accent while the field has focus.
 */
@Composable
internal fun ComposerFrame(
    focused: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherSize.composerMin / 2)
    val line =
        if (focused) {
            BorderStroke(TetherBorder.inputFocus, colors.accentInk)
        } else {
            BorderStroke(TetherBorder.hairline, colors.lineInput)
        }
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(colors.surface)
                .border(line, shape)
                .padding(TetherSpace.space1),
        content = content,
    )
}

/**
 * The field and the bar. With session controls they stack: the field, then the bar with the plus
 * button and the chips. Without them (Home) they share one row, so an idle composer is one line,
 * and the row grows as the text does.
 */
@Composable
internal fun ComposerRows(
    sessionControls: Boolean,
    plus: @Composable () -> Unit,
    field: @Composable (Modifier) -> Unit,
    bar: @Composable (Modifier) -> Unit,
) {
    if (sessionControls) {
        field(Modifier)
        bar(Modifier.fillMaxWidth().padding(top = TetherSpace.space0_5))
    } else {
        Row(verticalAlignment = Alignment.CenterVertically) {
            plus()
            field(Modifier.weight(1f))
            bar(Modifier)
        }
    }
}

/** The plus button, left of the field on Home. In a session the bar holds it instead. */
@Composable
internal fun PlusButton(onClick: () -> Unit) {
    TetherIconButton(
        icon = TetherIcons.Plus,
        contentDescription = stringResource(R.string.compose_plus_title),
        onClick = onClick,
    )
}

/** The plus sheet rows: every row in a session, and only the ones that work on Home. */
internal fun plusRowsFor(sessionControls: Boolean): List<PlusRow> =
    if (sessionControls) PlusRow.entries else HOME_PLUS_ROWS
