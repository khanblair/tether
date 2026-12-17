package app.tether.artifacts.viewer

import android.graphics.Canvas
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import app.tether.session.ColumnAlign
import app.tether.session.MarkdownTable

/** The pieces of a table: one piece per row, so a long table breaks between rows. */
internal fun tablePieces(
    table: MarkdownTable,
    type: PdfTypography,
    width: Float,
): List<PdfPiece> {
    if (table.header.isEmpty()) return emptyList()
    val colWidth = width / table.header.size
    val rows = listOf(table.header) + table.rows
    val pieces =
        rows.mapIndexed { index, cells ->
            rowPiece(cells, index == 0, table.align, colWidth, type)
        }
    return pieces + spacerPiece(type.gap)
}

/** One row: each cell is a layout, and the row is as tall as its tallest cell plus padding. */
private fun rowPiece(
    cells: List<String>,
    header: Boolean,
    align: List<ColumnAlign>,
    colWidth: Float,
    type: PdfTypography,
): PdfPiece {
    val pad = type.cellPad
    val layouts =
        cells.mapIndexed { column, cell ->
            val alignment = align.getOrElse(column) { ColumnAlign.START }
            cellLayout(cell, header, alignment, colWidth - 2 * pad, type)
        }
    val height = (layouts.maxOfOrNull { it.height } ?: 0).toFloat() + 2 * pad
    val row = TableRow(layouts, header, colWidth, height, pad)
    return PdfPiece(height, row::draw)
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
    private val height: Float,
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

    private fun drawCell(
        canvas: Canvas,
        layout: StaticLayout,
        x: Float,
        y: Float,
    ) {
        if (header) canvas.drawRect(x, y, x + colWidth, y + height, fillPaint(PDF_FILL))
        canvas.drawRect(x, y, x + colWidth, y + height, strokePaint(PDF_LINE, BORDER_PT))
        canvas.save()
        canvas.translate(x + pad, y + pad)
        layout.draw(canvas)
        canvas.restore()
    }
}
