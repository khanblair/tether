package app.tether.artifacts.viewer

import android.graphics.Typeface
import android.text.Layout
import android.text.TextPaint
import app.tether.session.LineKind
import app.tether.session.MarkdownBlock
import app.tether.session.MarkdownLine
import app.tether.session.markdownLines

/** The heading kinds that can serve as the title of a slide. */
internal val TITLE_KINDS = setOf(LineKind.HEADING_1, LineKind.HEADING_2)

private const val BULLET_CHAR = "\u2022"

/** Turns Markdown blocks into pieces at one type scale, one width, and one page height. */
internal class PdfFlow(
    private val type: PdfTypography,
    private val width: Float,
    private val maxHeight: Float,
) {
    /** The pieces of [blocks]. With [skipTitle], the first level 1 or 2 heading is left out. */
    fun blocks(
        blocks: List<MarkdownBlock>,
        skipTitle: Boolean = false,
    ): List<PdfPiece> {
        val result = mutableListOf<PdfPiece>()
        var skip = skipTitle
        for (block in blocks) {
            if (block.code) {
                result.addAll(codePieces(block.text))
            } else {
                val (lines, stillSkipping) = withoutTitle(markdownLines(block.text), skip)
                skip = stillSkipping
                lines.forEach { result.addAll(linePieces(it)) }
            }
        }
        return result
    }

    /** The [lines] without their first title when [skip] is set, and whether to keep skipping. */
    private fun withoutTitle(
        lines: List<MarkdownLine>,
        skip: Boolean,
    ): Pair<List<MarkdownLine>, Boolean> {
        val title = if (skip) lines.indexOfFirst { it.kind in TITLE_KINDS } else -1
        return if (title < 0) {
            lines to skip
        } else {
            lines.filterIndexed { index, _ -> index != title } to false
        }
    }

    private fun linePieces(line: MarkdownLine): List<PdfPiece> =
        when (line.kind) {
            LineKind.PLAIN -> paragraphsOf(line.text).flatMap(::paragraph)
            LineKind.HEADING_1 -> heading(line.text, type.heading1)
            LineKind.HEADING_2 -> heading(line.text, type.heading2)
            LineKind.HEADING_3 -> heading(line.text, type.heading3)
            LineKind.BULLET -> listItem(BULLET_CHAR, line)
            LineKind.NUMBERED -> listItem(line.marker, line)
            LineKind.QUOTE -> quote(line.text)
            LineKind.RULE -> rule()
            LineKind.TABLE -> line.table?.let { tablePieces(it, type, width, maxHeight) }.orEmpty()
        }

    private fun paragraph(text: String): List<PdfPiece> =
        pieces(
            inlinePdfText(text),
            textPaint(type.body, PDF_TEXT, Typeface.NORMAL, PDF_SANS),
            TextFrame(after = type.gap),
        )

    private fun heading(
        text: String,
        size: Float,
    ): List<PdfPiece> =
        pieces(
            inlinePdfText(text),
            textPaint(size, PDF_TEXT, Typeface.BOLD, PDF_SANS),
            TextFrame(before = type.headingBefore, after = type.headingAfter),
        )

    private fun quote(text: String): List<PdfPiece> =
        pieces(
            inlinePdfText(text),
            textPaint(type.body, PDF_SECONDARY, Typeface.ITALIC, PDF_SANS),
            TextFrame(after = type.gap, decor = Decor.QUOTE_BAR),
            indent = type.quoteIndent,
        )

    /** A list item: the marker sits one level in, and the text sits one step further in. */
    private fun listItem(
        marker: String,
        line: MarkdownLine,
    ): List<PdfPiece> {
        val indent = (line.level + 1) * type.levelIndent
        return pieces(
            inlinePdfText(line.text),
            textPaint(type.body, PDF_TEXT, Typeface.NORMAL, PDF_SANS),
            TextFrame(after = type.gap / 2),
            indent = indent,
            marker = Marker(marker, -type.levelIndent),
        )
    }

    private fun codePieces(text: String): List<PdfPiece> {
        val pad = type.codePad
        val spec =
            TextSpec(
                paint = textPaint(type.code, PDF_TEXT, Typeface.NORMAL, PDF_MONO),
                width = (width - 2 * pad).toInt(),
                align = Layout.Alignment.ALIGN_NORMAL,
                indent = pad,
            )
        val frame = TextFrame(after = type.gap, pad = pad, decor = Decor.CODE_BOX)
        return textPieces(text, spec, frame, maxHeight)
    }

    private fun rule(): List<PdfPiece> {
        val gap = type.gap
        val height = gap + HAIRLINE_PT + gap
        return listOf(
            PdfPiece(height) { canvas, left, y ->
                val top = y + gap
                canvas.drawRect(left, top, left + width, top + HAIRLINE_PT, fillPaint(PDF_LINE))
            },
        )
    }

    /** Pieces of text at the full width, minus [indent]. */
    private fun pieces(
        text: CharSequence,
        paint: TextPaint,
        frame: TextFrame,
        indent: Float = 0f,
        marker: Marker? = null,
    ): List<PdfPiece> {
        val spec =
            TextSpec(
                paint = paint,
                width = (width - indent).toInt(),
                align = Layout.Alignment.ALIGN_NORMAL,
                indent = indent,
                marker = marker,
            )
        return textPieces(text, spec, frame, maxHeight)
    }
}
