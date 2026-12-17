package app.tether.artifacts.viewer

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import app.tether.artifacts.ArtifactFormat
import java.io.ByteArrayOutputStream

/** The size of the page footer text, in points. */
private const val FOOTER_PT = 10f

/** Draws an artifact's Markdown as a PDF on the phone, with [PdfDocument]. */
internal object PdfExport {
    /**
     * The PDF bytes of [text]. A document is laid out as A4 pages and a deck as 16:9 slides. Any
     * other format has no layout, so it throws.
     */
    fun render(
        format: ArtifactFormat,
        text: String,
    ): ByteArray {
        val pages =
            when (format) {
                ArtifactFormat.Document -> documentPages(text)
                ArtifactFormat.Slides -> deckPages(text)
                else -> throw IllegalArgumentException("No PDF layout for $format")
            }
        return writePdf(pages)
    }

    private fun writePdf(pages: List<PdfPage>): ByteArray {
        val document = PdfDocument()
        try {
            pages.forEachIndexed { index, page -> writePage(document, index + 1, page) }
            val out = ByteArrayOutputStream()
            document.writeTo(out)
            return out.toByteArray()
        } finally {
            document.close()
        }
    }

    private fun writePage(
        document: PdfDocument,
        number: Int,
        page: PdfPage,
    ) {
        val info = PdfDocument.PageInfo.Builder(page.width, page.height, number).create()
        val drawn = document.startPage(info)
        try {
            drawPage(drawn.canvas, page)
        } finally {
            document.finishPage(drawn)
        }
    }

    /** Draws the pieces from the top margin down, then the footer if the page has one. */
    private fun drawPage(
        canvas: Canvas,
        page: PdfPage,
    ) {
        var y = page.margin
        for (piece in page.pieces) {
            piece.draw(canvas, page.margin, y)
            y += piece.height
        }
        page.footer?.let { drawFooter(canvas, page, it) }
    }

    /** Draws [text] at the bottom right, inside the bottom margin. */
    private fun drawFooter(
        canvas: Canvas,
        page: PdfPage,
        text: String,
    ) {
        val paint = textPaint(FOOTER_PT, PDF_MUTED, Typeface.NORMAL, PDF_SANS)
        paint.textAlign = Paint.Align.RIGHT
        val x = page.width - page.margin
        canvas.drawText(text, x, page.height - page.margin / 2, paint)
    }
}
