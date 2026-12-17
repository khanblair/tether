package app.tether.artifacts.viewer

import android.graphics.Canvas
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import androidx.core.graphics.withClip
import androidx.core.graphics.withTranslation
import app.tether.session.ColumnAlign
import app.tether.session.MarkdownTable

/**
 * The pieces of a table: one piece per row, so a long table breaks between rows. A row taller than
 * [maxHeight] is cut into several pieces, so none of its text is lost.
 */
internal fun tablePieces(
    table: MarkdownTable,
    type: PdfTypography,
    width: Float,
    maxHeight: Float,
): List<PdfPiece> {
    if (table.header.isEmpty()) return emptyList()
    val colWidth = width / table.header.size
    val rows = listOf(table.header) + table.rows
    val pieces =
        rows.flatMapIndexed { index, cells ->
            rowPieces(buildRow(cells, index == 0, table.align, colWidth, type), maxHeight)
        }
    return pieces + spacerPiece(type.gap)
}

/** One row: each cell is a layout, and the row is as tall as its tallest cell plus padding. */
private fun buildRow(
    cells: List<String>,
    header: Boolean,
    align: List<ColumnAlign>,
    colWidth: Float,
    type: PdfTypography,
): TableRow {
    val pad = type.cellPad
    val layouts =
        cells.mapIndexed { column, cell ->
            val alignment = align.getOrElse(column) { ColumnAlign.START }
            cellLayout(cell, header, alignment, colWidth - 2 * pad, type)
        }
    val height = (layouts.maxOfOrNull { it.height } ?: 0).toFloat() + 2 * pad
    return TableRow(layouts, header, colWidth, height, pad)
}

/** One piece for a row that fits a page, or one piece per run of lines for a row that does not. */
private fun rowPieces(
    row: TableRow,
    maxHeight: Float,
): List<PdfPiece> {
    if (row.height <= maxHeight) return listOf(PdfPiece(row.height, row::draw))
    val cuts = row.cutPoints()
    return splitLines(cuts, maxHeight).map { range ->
        val top = cuts[range.first]
        val bottom = cuts[range.last + 1]
        PdfPiece(bottom - top) { canvas, left, y -> row.drawSlice(canvas, left, y, top, bottom) }
    }
}

private fun cellLayout(
    cell: String,
    header: Boolean,
    align: ColumnAlign,
    width: Float,
    type: PdfTypography,
): StaticLayout {
    val style = if (header) Typeface.BOLD else Typeface.NORMAL
    val paint = textPaint(type.body, PDF_TEXT, style, PDF_SANS)
    return buildLayout(inlinePdfText(cell), paint, width.toInt(), alignmentOf(align))
}

private fun alignmentOf(align: ColumnAlign): Layout.Alignment =
    when (align) {
        ColumnAlign.START -> Layout.Alignment.ALIGN_NORMAL
        ColumnAlign.CENTER -> Layout.Alignment.ALIGN_CENTER
        ColumnAlign.END -> Layout.Alignment.ALIGN_OPPOSITE
    }

/** A table row: a hairline box per cell, a fill under the header, and the cell text. */
private class TableRow(
    private val layouts: List<StaticLayout>,
    private val header: Boolean,
    private val colWidth: Float,
    val height: Float,
    private val pad: Float,
) {
    fun draw(
        canvas: Canvas,
        left: Float,
        y: Float,
    ) {
        layouts.forEachIndexed { column, layout ->
            drawCell(canvas, layout, left + column * colWidth, y)
        }
    }

    /** Draws the part of the row from [top] to [bottom], with its top edge at [y]. */
    fun drawSlice(
        canvas: Canvas,
        left: Float,
        y: Float,
        top: Float,
        bottom: Float,
    ) {
        canvas.withClip(left, y, left + colWidth * layouts.size, y + (bottom - top)) {
            draw(this, left, y - top)
        }
    }

    /**
     * Where the row may be cut: its top, its bottom, and the line edges of every cell, in order.
     * A cut between two edges of one cell can fall inside a line of another cell. That line is
     * then drawn in two parts, one on each page, so none of its text is lost.
     */
    fun cutPoints(): List<Float> =
        (listOf(0f, height) + layouts.flatMap { lineEdges(it) }).distinct().sorted()

    private fun lineEdges(layout: StaticLayout): List<Float> =
        (0..layout.lineCount).map { pad + layout.getLineTop(it) }.filter { it <= height }

    private fun drawCell(
        canvas: Canvas,
        layout: StaticLayout,
        x: Float,
        y: Float,
    ) {
        if (header) canvas.drawRect(x, y, x + colWidth, y + height, fillPaint(PDF_FILL))
        canvas.drawRect(x, y, x + colWidth, y + height, strokePaint(PDF_LINE, BORDER_PT))
        canvas.withTranslation(x + pad, y + pad) { layout.draw(this) }
    }
}
