package app.tether.artifacts.viewer

import android.graphics.Paint
import android.graphics.Typeface
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint

private const val BODY_PT = 11f
private const val HEADING_1_PT = 22f
private const val HEADING_2_PT = 17f
private const val HEADING_3_PT = 13f
private const val CODE_PT = 9.5f
private const val GAP_PT = 8f
private const val HEADING_BEFORE_PT = 14f
private const val HEADING_AFTER_PT = 6f
private const val LEVEL_INDENT_PT = 18f
private const val QUOTE_INDENT_PT = 14f
private const val CODE_PAD_PT = 6f
private const val CELL_PAD_PT = 4f
private const val LINE_SPACING = 1.25f

/** The width of the bar beside a quote, in points. */
internal const val QUOTE_BAR_PT = 2f

/** The thickness of a horizontal rule, in points. */
internal const val HAIRLINE_PT = 0.75f

/** The thickness of a table border, in points. */
internal const val BORDER_PT = 0.5f

internal const val PDF_SANS = "sans-serif"
internal const val PDF_MONO = "monospace"

internal val PDF_TEXT = 0xFF111111.toInt()
internal val PDF_SECONDARY = 0xFF555555.toInt()
internal val PDF_LINE = 0xFFCCCCCC.toInt()
internal val PDF_FILL = 0xFFF2F2F2.toInt()
internal val PDF_MUTED = 0xFF888888.toInt()

/** Sizes and spacing in points for one type scale. A document uses a scale of 1. */
internal class PdfTypography(
    scale: Float,
) {
    val body = BODY_PT * scale
    val heading1 = HEADING_1_PT * scale
    val heading2 = HEADING_2_PT * scale
    val heading3 = HEADING_3_PT * scale
    val code = CODE_PT * scale
    val gap = GAP_PT * scale
    val headingBefore = HEADING_BEFORE_PT * scale
    val headingAfter = HEADING_AFTER_PT * scale
    val levelIndent = LEVEL_INDENT_PT * scale
    val quoteIndent = QUOTE_INDENT_PT * scale
    val codePad = CODE_PAD_PT * scale
    val cellPad = CELL_PAD_PT * scale
}

/** A text paint with the given size, color, Typeface style, and family name. */
internal fun textPaint(
    size: Float,
    color: Int,
    style: Int,
    family: String,
): TextPaint =
    TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = size
        this.color = color
        typeface = Typeface.create(family, style)
    }

/** A solid fill paint. */
internal fun fillPaint(color: Int): Paint =
    Paint().apply {
        this.color = color
        style = Paint.Style.FILL
    }

/** A hairline stroke paint. */
internal fun strokePaint(
    color: Int,
    width: Float,
): Paint =
    Paint().apply {
        this.color = color
        style = Paint.Style.STROKE
        strokeWidth = width
    }

/** A static layout with the PDF line spacing. A width below 1 point is set to 1. */
internal fun buildLayout(
    text: CharSequence,
    paint: TextPaint,
    width: Int,
    align: Layout.Alignment,
): StaticLayout =
    StaticLayout.Builder
        .obtain(text, 0, text.length, paint, width.coerceAtLeast(1))
        .setAlignment(align)
        .setLineSpacing(0f, LINE_SPACING)
        .setIncludePad(false)
        .build()
