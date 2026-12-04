package app.tether.files

import app.tether.core.generated.HighlightLineView

/** A highlight gateway for unit tests. It returns [lines] and counts the calls. */
class FakeHighlightGateway : HighlightGateway {
    var lines: List<HighlightLineView> = emptyList()
    var calls = 0

    override fun highlight(
        path: String,
        text: String,
    ): List<HighlightLineView> {
        calls++
        return lines
    }
}
