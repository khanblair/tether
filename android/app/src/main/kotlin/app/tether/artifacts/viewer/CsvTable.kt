package app.tether.artifacts.viewer

/**
 * Splits CSV text into rows of fields, following RFC 4180. A quoted field may hold commas, line
 * breaks, and doubled quotes. Both LF and CRLF end a row, and a trailing line break adds no
 * empty row. A blank line in the middle gives a row with one empty field.
 */
fun parseCsv(text: String): List<List<String>> = CsvReader(text).read()

/** One pass over the text. [pending] is true while a field or a row has started but not ended. */
private class CsvReader(
    private val text: String,
) {
    private val rows = mutableListOf<List<String>>()
    private var row = mutableListOf<String>()
    private val field = StringBuilder()
    private var inQuotes = false
    private var pending = false
    private var index = 0

    fun read(): List<List<String>> {
        while (index < text.length) {
            val c = text[index]
            if (inQuotes) quoted(c) else unquoted(c)
            index++
        }
        if (pending) endRow()
        return rows
    }

    private fun quoted(c: Char) {
        when {
            c == '"' && next() == '"' -> {
                field.append('"')
                index++
            }
            c == '"' -> inQuotes = false
            else -> field.append(c)
        }
    }

    private fun unquoted(c: Char) {
        when (c) {
            '"' -> {
                inQuotes = true
                pending = true
            }
            ',' -> {
                endField()
                pending = true
            }
            '\r', '\n' -> {
                if (c == '\r' && next() == '\n') index++
                endRow()
                pending = false
            }
            else -> {
                field.append(c)
                pending = true
            }
        }
    }

    private fun next(): Char? = text.getOrNull(index + 1)

    private fun endField() {
        row.add(field.toString())
        field.clear()
    }

    private fun endRow() {
        endField()
        rows += row
        row = mutableListOf()
    }
}
