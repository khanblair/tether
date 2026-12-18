package app.tether.artifacts.viewer

import android.graphics.Typeface
import android.text.Layout
import android.text.TextPaint
import app.tether.session.LineKind
import app.tether.session.MarkdownBlock
import app.tether.session.MarkdownLine
import app.tether.session.markdownLines
import app.tether.session.splitMarkdown
import kotlin.math.pow

/** A 16:9 slide, in points. */
private const val SLIDE_WIDTH = 960
private const val SLIDE_HEIGHT = 540
private const val SLIDE_MARGIN = 48
private const val SLIDE_CONTENT_WIDTH = SLIDE_WIDTH - 2 * SLIDE_MARGIN
private const val SLIDE_CONTENT_HEIGHT = SLIDE_HEIGHT - 2 * SLIDE_MARGIN

/** A slide body is 20 points, so the document type scale is multiplied by this. */
private const val DECK_BODY_PT = 20f
private const val DOCUMENT_BODY_PT = 11f
private const val DECK_BODY_SCALE = DECK_BODY_PT / DOCUMENT_BODY_PT

private const val TITLE_PT = 44f
private const val SUBTITLE_PT = 24f
private const val SLIDE_TITLE_PT = 32f
private const val SLIDE_TITLE_GAP_PT = 18f
private const val TITLE_SUBTITLE_GAP_PT = 12f

/** A slide that is too tall is set again at this factor, up to [MAX_SHRINKS] times. */
private const val SHRINK = 0.9f
private const val MAX_SHRINKS = 6

/**
 * The pages of a deck: one 16:9 page per slide, numbered "n / N" at the bottom right. A slide that
 * is still too tall after the last shrink continues on more pages with the same number, so no text
 * is lost.
 */
internal fun deckPages(markdown: String): List<PdfPage> {
    val slides = splitDeck(markdown)
    val pages =
        slides.flatMapIndexed { index, slide ->
            slidePages(slide, "${index + 1} / ${slides.size}")
        }
    return pages.ifEmpty { slidePages("", "") }
}

private fun slidePages(
    slide: String,
    footer: String,
): List<PdfPage> {
    val blocks = splitMarkdown(slide)
    val title = isTitleSlide(slide)
    val pieces = fitSlide(blocks, title)
    val groups = paginate(pieces.map { it.height }, SLIDE_CONTENT_HEIGHT.toFloat())
    if (groups.size > 1) {
        return groups.map { group ->
            slidePage(group.map { pieces[it] }, footer)
        }
    }
    val centering = if (title) listOf(spacerPiece(centerOffset(pieces))) else emptyList()
    return listOf(slidePage(centering + pieces, footer))
}

private fun slidePage(
    pieces: List<PdfPiece>,
    footer: String,
) = PdfPage(SLIDE_WIDTH, SLIDE_HEIGHT, SLIDE_MARGIN.toFloat(), pieces, footer)

/** The space above a title slide's content that centers it vertically. */
private fun centerOffset(pieces: List<PdfPiece>): Float =
    ((SLIDE_CONTENT_HEIGHT - heightOf(pieces)) / 2).coerceAtLeast(0f)

/** The pieces at full size, or at the smallest size of the shrink steps that fits the slide. */
private fun fitSlide(
    blocks: List<MarkdownBlock>,
    title: Boolean,
): List<PdfPiece> {
    var pieces = slidePieces(blocks, title, 1f)
    var step = 0
    while (heightOf(pieces) > SLIDE_CONTENT_HEIGHT && step < MAX_SHRINKS) {
        step++
        pieces = slidePieces(blocks, title, SHRINK.pow(step))
    }
    return pieces
}

private fun heightOf(pieces: List<PdfPiece>): Float =
    pieces.fold(0f) { sum, piece -> sum + piece.height }

/** The pieces of one slide at a shrink factor: a title slide, or a content slide. */
private fun slidePieces(
    blocks: List<MarkdownBlock>,
    title: Boolean,
    shrink: Float,
): List<PdfPiece> {
    val lines = proseLines(blocks)
    return if (title) {
        titlePieces(lines, shrink)
    } else {
        contentPieces(lines, blocks, shrink)
    }
}

/** A title slide: the title, then the subtitle, both centered. */
private fun titlePieces(
    lines: List<MarkdownLine>,
    shrink: Float,
): List<PdfPiece> {
    val title = lines.firstOrNull { it.kind in TITLE_KINDS }?.text.orEmpty()
    val subtitle =
        lines.filter { it.kind == LineKind.PLAIN }.flatMap { paragraphsOf(it.text) }.firstOrNull()
    val titleGap = if (subtitle == null) 0f else TITLE_SUBTITLE_GAP_PT * shrink
    val titlePaint = textPaint(TITLE_PT * shrink, PDF_TEXT, Typeface.BOLD, PDF_SANS)
    val titleBlock =
        slideText(title, titlePaint, TextFrame(after = titleGap), Layout.Alignment.ALIGN_CENTER)
    val subtitlePaint = textPaint(SUBTITLE_PT * shrink, PDF_SECONDARY, Typeface.NORMAL, PDF_SANS)
    val subtitleBlock =
        subtitle?.let { slideText(it, subtitlePaint, TextFrame(), Layout.Alignment.ALIGN_CENTER) }
    return titleBlock + subtitleBlock.orEmpty()
}

/** A content slide: the title at the top, 18 points of space, then the body. */
private fun contentPieces(
    lines: List<MarkdownLine>,
    blocks: List<MarkdownBlock>,
    shrink: Float,
): List<PdfPiece> {
    val heading = lines.firstOrNull { it.kind in TITLE_KINDS }?.text
    val titleBlock =
        heading?.let {
            val paint = textPaint(SLIDE_TITLE_PT * shrink, PDF_TEXT, Typeface.BOLD, PDF_SANS)
            val frame = TextFrame(after = SLIDE_TITLE_GAP_PT * shrink)
            slideText(it, paint, frame, Layout.Alignment.ALIGN_NORMAL)
        }
    val flow =
        PdfFlow(
            PdfTypography(DECK_BODY_SCALE * shrink),
            SLIDE_CONTENT_WIDTH.toFloat(),
            SLIDE_CONTENT_HEIGHT.toFloat(),
        )
    val body = flow.blocks(blocks, skipTitle = heading != null)
    return titleBlock.orEmpty() + body
}

/** Pieces of one line of slide text, across the full slide width. */
private fun slideText(
    text: String,
    paint: TextPaint,
    frame: TextFrame,
    align: Layout.Alignment,
): List<PdfPiece> {
    val spec = TextSpec(paint, SLIDE_CONTENT_WIDTH, align, indent = 0f)
    return textPieces(inlinePdfText(text), spec, frame, SLIDE_CONTENT_HEIGHT.toFloat())
}

/** The lines of a slide outside its code blocks, in order. */
private fun proseLines(blocks: List<MarkdownBlock>): List<MarkdownLine> =
    blocks.filter { !it.code }.flatMap { markdownLines(it.text) }
