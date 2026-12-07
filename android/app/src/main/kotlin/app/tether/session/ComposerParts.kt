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
internal fun composerHintRes(inSession: Boolean): Int =
    if (inSession) R.string.composer_hint else R.string.composer_hint_start

/**
 * The rounded input box, like a field in a chat app: a surface whose corner radius is half its
 * one-line height, so one line is a pill like the chips above it, and a taller box keeps the same
 * soft corner. It has a sunken fill like the drawer's search pill, and an accent line while the
 * field has focus.
 */
@Composable
internal fun ComposerFrame(
    focused: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = TetherTheme.colors
    val shape = RoundedCornerShape(TetherSize.composerMin / 2)
    val line = if (focused) BorderStroke(TetherBorder.inputFocus, colors.accentInk) else null
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(colors.surfaceSunken)
                .then(if (line != null) Modifier.border(line, shape) else Modifier)
                .padding(TetherSpace.space1),
        content = content,
    )
}

/**
 * The plus button, the field, and the bar in one row, in a session and on Home alike. An idle
 * composer is one line, and the row grows as the text does.
 */
@Composable
internal fun ComposerRows(
    plus: @Composable () -> Unit,
    field: @Composable (Modifier) -> Unit,
    bar: @Composable (Modifier) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        plus()
        field(Modifier.weight(1f))
        bar(Modifier)
    }
}

/** The plus button, left of the field. */
@Composable
internal fun PlusButton(onClick: () -> Unit) {
    TetherIconButton(
        icon = TetherIcons.Plus,
        contentDescription = stringResource(R.string.compose_plus_title),
        onClick = onClick,
    )
}

/**
 * The plus sheet rows: every row in a session, and only the ones that work on Home. A chat has no
 * project, so its session rows drop the "@" mention, which searches project files.
 */
internal fun plusRowsFor(
    inSession: Boolean,
    isChat: Boolean = false,
): List<PlusRow> =
    when {
        !inSession -> HOME_PLUS_ROWS
        isChat -> PlusRow.entries.filterNot { it == PlusRow.MENTION }
        else -> PlusRow.entries
    }
