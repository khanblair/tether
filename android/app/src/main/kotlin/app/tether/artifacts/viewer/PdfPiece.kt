package app.tether.artifacts.viewer

import android.graphics.Canvas
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.core.graphics.withTranslation

/** One piece of a page: its height, and a draw call that takes the left edge and the top edge. */
internal class PdfPiece(
    val height: Float,
    val draw: (Canvas, Float, Float) -> Unit,
)

/** A piece with no ink, used for space. */
internal fun spacerPiece(height: Float): PdfPiece = PdfPiece(height) { _, _, _ -> }

/** A list marker. [x] is its position, counted from the text indent, so it is often negative. */
internal class Marker(
    val text: String,
    val x: Float,
)

/** How one text block is set: its paint, its width, its alignment, and its indent. */
internal class TextSpec(
    val paint: TextPaint,
    val width: Int,
    val align: Layout.Alignment,
    val indent: Float,
    val marker: Marker? = null,
)

/** The ornament around a text block: none, a bar at the left, or a filled box. */
internal enum class Decor { NONE, QUOTE_BAR, CODE_BOX }

/** The space and the box around a text block. [pad] is the inner padding above and below. */
internal class TextFrame(
    val before: Float = 0f,
    val after: Float = 0f,
    val pad: Float = 0f,
    val decor: Decor = Decor.NONE,
)

/**
 * The pieces of one text block. A block taller than [maxHeight] is cut at line boundaries. Every
 * cut piece repeats the box and the padding. Space before goes on the first piece, and space after
 * on the last.
 */
internal fun textPieces(
    text: CharSequence,
    spec: TextSpec,
    frame: TextFrame,
    maxHeight: Float,
): List<PdfPiece> {
    val layout = buildLayout(text, spec.paint, spec.width, spec.align)
    val tops = (0..layout.lineCount).map { layout.getLineTop(it).toFloat() }
    val chunkMax = maxHeight - frame.before - frame.after - 2 * frame.pad
    val ranges = splitLines(tops, chunkMax)
    return ranges.mapIndexed { index, range ->
        val span =
            LineSpan(
                top = tops[range.first],
                bottom = tops[range.last + 1],
                before = if (index == 0) frame.before else 0f,
                after = if (index == ranges.lastIndex) frame.after else 0f,
                first = index == 0,
            )
        val chunk = TextChunk(layout, spec, frame, span)
        PdfPiece(chunk.height, chunk::draw)
    }
}

/** The lines of one piece: their top and bottom in layout points, and the space around them. */
private class LineSpan(
    val top: Float,
    val bottom: Float,
    val before: Float,
    val after: Float,
    val first: Boolean,
)

/** One piece of a text block: a clipped view of the shared layout, with its box and marker. */
private class TextChunk(
    private val layout: StaticLayout,
    private val spec: TextSpec,
    private val frame: TextFrame,
    private val span: LineSpan,
) {
    private val contentHeight = span.bottom - span.top

    val height = span.before + contentHeight + 2 * frame.pad + span.after

    fun draw(
        canvas: Canvas,
        left: Float,
        y: Float,
    ) {
        val boxTop = y + span.before
        drawDecor(canvas, left, boxTop, contentHeight + 2 * frame.pad)
        canvas.withTranslation(left + spec.indent, boxTop + frame.pad - span.top) {
            if (span.first) spec.marker?.let { drawMarker(this, it) }
            clipRect(0f, span.top, spec.width.toFloat(), span.bottom)
            layout.draw(this)
        }
    }

    private fun drawDecor(
        canvas: Canvas,
        left: Float,
        top: Float,
        height: Float,
    ) {
        when (frame.decor) {
            Decor.NONE -> Unit
            Decor.QUOTE_BAR ->
                canvas.drawRect(left, top, left + QUOTE_BAR_PT, top + height, fillPaint(PDF_LINE))
            Decor.CODE_BOX -> {
                val right = left + spec.indent + spec.width + frame.pad
                canvas.drawRect(left, top, right, top + height, fillPaint(PDF_FILL))
            }
        }
    }

    private fun drawMarker(
        canvas: Canvas,
        marker: Marker,
    ) {
        canvas.drawText(marker.text, marker.x, layout.getLineBaseline(0).toFloat(), spec.paint)
    }
}
