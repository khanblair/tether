package app.tether.artifacts.viewer

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSpace
import app.tether.session.LineKind
import app.tether.session.MarkdownBlocks
import app.tether.session.markdownLines
import app.tether.session.splitMarkdown

/**
 * The preview of a deck: one card per slide in a pager, and "2 of 9" under it. Each slide is
 * drawn with the same Markdown as a document. A deck with no slide shows its text as it is.
 */
@Composable
internal fun DeckPreview(text: String) {
    val slides = remember(text) { splitDeck(text) }
    if (slides.isEmpty()) {
        DeckCard(text)
        return
    }
    val pager = rememberPagerState { slides.size }
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        HorizontalPager(
            state = pager,
            modifier = Modifier.weight(1f).fillMaxWidth(),
            pageSpacing = TetherSpace.space3,
        ) { index ->
            DeckCard(slides[index])
        }
        Text(
            text =
                stringResource(
                    R.string.artifact_viewer_slide_position,
                    pager.currentPage + 1,
                    slides.size,
                ),
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text2,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth().padding(bottom = TetherSpace.space2),
        )
    }
}

/**
 * One slide on a card with a soft border. A title slide is centered, as the exported file shows
 * it. Any other slide starts at the top and scrolls when it is taller than the card.
 */
@Composable
private fun DeckCard(markdown: String) {
    val shape = RoundedCornerShape(TetherRadius.md)
    val title = remember(markdown) { isTitleSlide(markdown) }
    Box(
        modifier =
            Modifier
                .fillMaxSize()
                .clip(shape)
                .border(TetherBorder.hairline, TetherTheme.colors.line, shape),
        contentAlignment = if (title) Alignment.Center else Alignment.TopStart,
    ) {
        if (title) {
            Column(
                modifier = Modifier.fillMaxWidth().padding(TetherSpace.space4),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
            ) {
                MarkdownBlocks(source = markdown, centered = true)
            }
        } else {
            Column(
                modifier =
                    Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(TetherSpace.space4),
            ) {
                MarkdownBlocks(source = markdown)
            }
        }
    }
}

/**
 * Whether [markdown] is a title slide: it has a heading of level 1 or 2 and nothing else except at
 * most one paragraph. This is the same rule as `SlideLayout::Title` in the Rust deck reader.
 */
internal fun isTitleSlide(markdown: String): Boolean {
    val blocks = splitMarkdown(markdown)
    val lines = blocks.flatMap { markdownLines(it.text) }
    val title = lines.indexOfFirst { it.kind in TITLE_KINDS }
    val rest =
        lines.filterIndexed { index, _ -> index != title }.flatMap { line ->
            val count = if (line.kind == LineKind.PLAIN) paragraphsOf(line.text).size else 1
            List(count) { line.kind }
        }
    val onlyOneParagraph = rest.isEmpty() || (rest.size == 1 && rest[0] == LineKind.PLAIN)
    return title >= 0 && blocks.none { it.code } && onlyOneParagraph
}

private val BLANK_LINE = Regex("\n[ \t]*\n")

/**
 * The paragraphs of the text of one plain line. The line reader joins the lines of a paragraph and
 * the blank lines around it into one text, so a blank line splits it again. Empty ones are dropped.
 */
internal fun paragraphsOf(text: String): List<String> =
    text.split(BLANK_LINE).map { it.trim() }.filter { it.isNotEmpty() }

/**
 * Splits a Markdown deck into the text of each slide. A line that is only `---`, with nothing
 * before it, ends a slide, unless it sits inside a fenced code block. A slide with no text is
 * dropped. This is the same rule as the Rust deck reader, which the tests of both share.
 */
internal fun splitDeck(markdown: String): List<String> {
    val slides = mutableListOf<String>()
    val current = mutableListOf<String>()
    var fence: Pair<Char, Int>? = null

    fun endSlide() {
        val text = current.joinToString("\n").trim()
        if (text.isNotEmpty()) slides += text
        current.clear()
    }
    for (line in markdown.lines()) {
        val open = fence
        val start = fenceStart(line)
        when {
            open != null -> {
                current += line
                if (closesFence(line, open.first, open.second)) fence = null
            }
            start != null -> {
                current += line
                fence = start
            }
            isSlideSeparator(line) -> endSlide()
            else -> current += line
        }
    }
    endSlide()
    return slides
}

private const val MIN_FENCE = 3

private fun isSlideSeparator(line: String): Boolean =
    line.isNotEmpty() && !line[0].isWhitespace() && line.trimEnd() == "---"

/** The character and length of a fence that opens on [line], or null when it opens none. */
private fun fenceStart(line: String): Pair<Char, Int>? {
    val mark = line.firstOrNull()?.takeIf { it == '`' || it == '~' } ?: return null
    val length = line.takeWhile { it == mark }.length
    return if (length >= MIN_FENCE) mark to length else null
}

private fun closesFence(
    line: String,
    mark: Char,
    length: Int,
): Boolean {
    val trimmed = line.trimEnd()
    val count = trimmed.takeWhile { it == mark }.length
    return count >= length && trimmed.substring(count).isBlank()
}
