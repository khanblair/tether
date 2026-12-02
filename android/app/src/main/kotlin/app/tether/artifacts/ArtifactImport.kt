package app.tether.artifacts

import org.json.JSONArray
import org.json.JSONObject

/** Import only bounded local text. The Rust save path validates the resulting payload again. */
internal fun parseCsvData(text: String): DataContent {
    require(text.length <= MAX_IMPORT_CHARS)
    val scanner = CsvScanner(MAX_IMPORT_ROWS)
    text.forEach(scanner::feed)
    val rows = scanner.finish()
    require(rows.isNotEmpty())
    val columns = rows.first()
    require(columns.isNotEmpty() && columns.size <= MAX_IMPORT_COLUMNS)
    return DataContent(
        columns = columns,
        rows =
            rows.drop(1).map { values ->
                columns.indices.map { column -> valueFromText(values.getOrNull(column).orEmpty()) }
            },
        chart = null,
    )
}

/**
 * Reads CSV one character at a time. A quote inside quoted text is decided by the next
 * character: a second quote is a literal quote, anything else closes the quoted text.
 */
private class CsvScanner(
    private val maxRows: Int,
) {
    private val rows = mutableListOf<List<String>>()
    private var row = mutableListOf<String>()
    private val field = StringBuilder()
    private var quoted = false
    private var quotePending = false
    private var skipLineFeed = false

    fun feed(char: Char) {
        val skip = skipLineFeed
        skipLineFeed = false
        if (skip && char == '\n') return
        if (quotePending) {
            quotePending = false
            if (char == '"') {
                field.append('"')
                return
            }
            quoted = false
        }
        when {
            char == '"' && quoted -> quotePending = true
            char == '"' -> quoted = true
            char == ',' && !quoted -> endField()
            (char == '\n' || char == '\r') && !quoted -> {
                endRow()
                skipLineFeed = char == '\r'
            }
            else -> field.append(char)
        }
    }

    fun finish(): List<List<String>> {
        if (quotePending) quoted = false
        quotePending = false
        require(!quoted)
        if (field.isNotEmpty() || row.isNotEmpty()) {
            endField()
            rows.add(row)
        }
        return rows
    }

    private fun endField() {
        row.add(field.toString())
        field.clear()
    }

    private fun endRow() {
        endField()
        rows.add(row)
        row = mutableListOf()
        require(rows.size <= maxRows)
    }
}

internal fun parseJsonData(text: String): DataContent {
    require(text.length <= MAX_IMPORT_CHARS)
    val trimmed = text.trim()
    val root = if (trimmed.startsWith("{")) JSONObject(trimmed) else null
    val rows = root?.optJSONArray("rows") ?: JSONArray(trimmed)
    require(rows.length() <= MAX_IMPORT_ROWS)
    val columns =
        root?.optJSONArray("columns")?.let { array ->
            (0 until array.length()).map { array.getString(it) }
        }
            ?: rows
                .optJSONObject(0)
                ?.keys()
                ?.asSequence()
                ?.toList()
                .orEmpty()
    require(columns.isNotEmpty() && columns.size <= MAX_IMPORT_COLUMNS)
    val values =
        (0 until rows.length()).map { rowIndex ->
            val objectRow = rows.optJSONObject(rowIndex)
            val arrayRow = rows.optJSONArray(rowIndex)
            columns.indices.map { column ->
                val value = objectRow?.opt(columns[column]) ?: arrayRow?.opt(column)
                dataValue(value)
            }
        }
    return DataContent(columns, values, null)
}

private fun valueFromText(text: String): DataValue =
    when {
        text.isBlank() -> DataValue(DataType.Null, "")
        text.equals(
            "true",
            true,
        ) ||
            text.equals("false", true) -> DataValue(DataType.Boolean, text.lowercase())
        text.toDoubleOrNull() != null -> DataValue(DataType.Number, text)
        else -> DataValue(DataType.Text, text)
    }

private fun dataValue(value: Any?): DataValue =
    when (value) {
        null, JSONObject.NULL -> DataValue(DataType.Null, "")
        is Boolean -> DataValue(DataType.Boolean, value.toString())
        is Number -> DataValue(DataType.Number, value.toString())
        else -> DataValue(DataType.Text, value.toString())
    }

internal const val MAX_IMPORT_CHARS = 1_000_000
private const val MAX_IMPORT_ROWS = 10_000
private const val MAX_IMPORT_COLUMNS = 256
