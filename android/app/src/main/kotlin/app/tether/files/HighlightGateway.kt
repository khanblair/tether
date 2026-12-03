package app.tether.files

import app.tether.core.generated.HighlightLineView
import app.tether.core.generated.highlightText

/**
 * What the file viewer needs from the Rust core for syntax colors. The call blocks, so callers
 * run it off the main thread. A fake implements this in unit tests, so no test loads the native
 * library.
 */
interface HighlightGateway {
    /** The syntax spans of [text], the content of the file at [path], one entry per line. */
    fun highlight(
        path: String,
        text: String,
    ): List<HighlightLineView>
}

/** The real gateway over the UniFFI `highlightText` function. */
class CoreHighlightGateway : HighlightGateway {
    override fun highlight(
        path: String,
        text: String,
    ): List<HighlightLineView> = highlightText(path, text)
}
