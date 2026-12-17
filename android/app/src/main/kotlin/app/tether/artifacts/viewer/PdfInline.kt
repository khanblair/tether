package app.tether.artifacts.viewer

import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.BackgroundColorSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.text.style.TypefaceSpan
import android.text.style.UnderlineSpan
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import app.tether.session.InlineStyles
import app.tether.session.inlineMarkdown
import kotlin.math.roundToInt

/** The background behind inline code in an exported file: a light gray. */
private val PDF_CODE_BACKGROUND = Color(0xFFEDEDED)

/** The inline styles of a PDF line: monospace code on a light gray, and no link handler. */
internal fun pdfInlineStyles(): InlineStyles =
    InlineStyles(
        code = SpanStyle(fontFamily = FontFamily.Monospace, background = PDF_CODE_BACKGROUND),
        onLink = null,
    )

/** The inline Markdown of [text] as styled text for a static layout. */
internal fun inlinePdfText(text: String): SpannableStringBuilder =
    spannableOf(inlineMarkdown(text, pdfInlineStyles()))

/** Copies the styled ranges of [annotated] onto a plain Android Spannable. */
private fun spannableOf(annotated: AnnotatedString): SpannableStringBuilder {
    val result = SpannableStringBuilder(annotated.text)
    for (range in annotated.spanStyles) {
        for (span in spansOf(range.item)) {
            result.setSpan(span, range.start, range.end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }
    return result
}

/** The Android spans that match the marks of one Compose [SpanStyle]. */
private fun spansOf(style: SpanStyle): List<Any> {
    val spans = mutableListOf<Any>()
    if (style.fontWeight == FontWeight.Bold) spans.add(StyleSpan(Typeface.BOLD))
    if (style.fontStyle == FontStyle.Italic) spans.add(StyleSpan(Typeface.ITALIC))
    if (style.fontFamily != null) spans.add(TypefaceSpan("monospace"))
    if (style.background != Color.Unspecified) {
        spans.add(BackgroundColorSpan(argbOf(style.background)))
    }
    val decoration = style.textDecoration
    if (decoration?.contains(TextDecoration.Underline) == true) spans.add(UnderlineSpan())
    if (decoration?.contains(TextDecoration.LineThrough) == true) spans.add(StrikethroughSpan())
    return spans
}

private fun argbOf(color: Color): Int =
    android.graphics.Color.argb(
        channel(color.alpha),
        channel(color.red),
        channel(color.green),
        channel(color.blue),
    )

private fun channel(value: Float): Int = (value * CHANNEL_MAX).roundToInt()

private const val CHANNEL_MAX = 255f
