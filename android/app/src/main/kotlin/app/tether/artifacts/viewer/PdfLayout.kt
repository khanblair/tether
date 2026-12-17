package app.tether.artifacts.viewer

import app.tether.session.splitMarkdown

/** A4 portrait, in points. */
private const val A4_WIDTH = 595
private const val A4_HEIGHT = 842
private const val DOC_MARGIN = 72f

/** One page to draw: its size, its margin, its pieces, and an optional footer text. */
internal class PdfPage(
    val width: Int,
    val height: Int,
    val margin: Float,
    val pieces: List<PdfPiece>,
    val footer: String?,
)

/** The pages of a document: A4 portrait, with text flowing from page to page. */
internal fun documentPages(markdown: String): List<PdfPage> {
    val contentWidth = A4_WIDTH - 2 * DOC_MARGIN
    val contentHeight = A4_HEIGHT - 2 * DOC_MARGIN
    val pieces =
        PdfFlow(PdfTypography(1f), contentWidth, contentHeight).blocks(splitMarkdown(markdown))
    return paginate(pieces.map { it.height }, contentHeight)
        .map { group -> PdfPage(A4_WIDTH, A4_HEIGHT, DOC_MARGIN, group.map { pieces[it] }, null) }
        .ifEmpty { listOf(PdfPage(A4_WIDTH, A4_HEIGHT, DOC_MARGIN, emptyList(), null)) }
}

/**
 * Groups consecutive block indexes into pages. A block starts a new page when it does not fit in
 * the rest of the page. A block taller than a page sits alone on its own page.
 */
internal fun paginate(
    heights: List<Float>,
    pageHeight: Float,
): List<List<Int>> {
    val pages = mutableListOf<MutableList<Int>>()
    var used = 0f
    heights.forEachIndexed { index, height ->
        if (pages.isEmpty() || used + height > pageHeight) {
            pages.add(mutableListOf())
            used = 0f
        }
        pages.last().add(index)
        used += height
    }
    return pages
}

/**
 * Cuts a text block into ranges of lines. Each range is as tall as [maxHeight] allows, but holds
 * at least one line. [tops] holds the top of every line, then the bottom of the last line.
 */
internal fun splitLines(
    tops: List<Float>,
    maxHeight: Float,
): List<IntRange> {
    val lineCount = tops.size - 1
    val ranges = mutableListOf<IntRange>()
    var start = 0
    while (start < lineCount) {
        var end = start + 1
        while (end < lineCount && tops[end + 1] - tops[start] <= maxHeight) end++
        ranges.add(start until end)
        start = end
    }
    return ranges
}
