package app.tether.updates

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.core.net.toUri
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.session.MarkdownBlocks

/**
 * A release's notes as Markdown in a sunken box: headings, bullets, bold, code, and links that open
 * in the browser. GitHub's own shorthand is drawn as links too (see [releaseNotesMarkdown]).
 * With [maxHeight] the box stops at that height and scrolls by itself, as it does on About. Without
 * it the box is as tall as the notes, for a parent that scrolls, as the update prompt does. Empty
 * notes draw nothing.
 */
@Composable
internal fun ReleaseNotes(
    notes: String,
    modifier: Modifier = Modifier,
    maxHeight: Dp? = null,
) {
    val context = LocalContext.current
    val markdown = remember(notes) { releaseNotesMarkdown(notes) }
    val scroll = rememberScrollState()
    if (markdown.isBlank()) return
    val shape = RoundedCornerShape(TetherRadius.sm)
    val limit = if (maxHeight == null) Modifier else Modifier.heightIn(max = maxHeight)
    val scrolling = if (maxHeight == null) Modifier else Modifier.verticalScroll(scroll)
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .then(limit)
                .clip(shape)
                .background(TetherTheme.colors.surfaceSunken)
                .border(TetherBorder.hairline, TetherTheme.colors.line, shape)
                .then(scrolling)
                .padding(TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        MarkdownBlocks(source = markdown, onLink = { openReleaseLink(context, it) })
    }
}

/** Opens a link from the notes in the browser. Only https links open; anything else is ignored. */
internal fun openReleaseLink(
    context: Context,
    url: String,
) {
    if (!url.startsWith("https://")) return
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()))
    } catch (ignored: ActivityNotFoundException) {
        // No browser is installed, so there is nothing to open.
    }
}
