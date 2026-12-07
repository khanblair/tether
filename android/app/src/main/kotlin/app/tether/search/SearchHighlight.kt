package app.tether.search

import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight

/**
 * The character ranges of [text] to mark, as half-open ranges, clipped to the text. Each range is
 * one match of a word of [query]. Clipping matters because the lowercase match can change length
 * for some letters.
 */
fun highlightSpans(
    text: String,
    query: String,
): List<IntRange> =
    matchRanges(text, query).mapNotNull { range ->
        val end = minOf(range.last + 1, text.length)
        if (range.first < end) range.first until end else null
    }

/** The text with each word of [query] in bold. Bold, not color, marks a match for every reader. */
fun highlightMatches(
    text: String,
    query: String,
): AnnotatedString =
    buildAnnotatedString {
        append(text)
        highlightSpans(text, query).forEach { span ->
            addStyle(SpanStyle(fontWeight = FontWeight.Bold), span.first, span.last + 1)
        }
    }
