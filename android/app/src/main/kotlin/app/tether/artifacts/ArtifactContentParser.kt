package app.tether.artifacts

import org.json.JSONArray
import org.json.JSONObject

/** One parser per artifact kind. Each takes the envelope's "content" object. */
internal fun parseDocContent(body: JSONObject): DocContent =
    DocContent(body.getJSONArray("blocks").objects().map(::parseDocBlock))

internal fun parseSlideContent(body: JSONObject): SlideContent =
    SlideContent(body.getJSONArray("slides").objects().map(::parseSlide))

internal fun parseSheetContent(body: JSONObject): SheetContent =
    SheetContent(body.getJSONArray("sheets").objects().map(::parseSheet))

internal fun parseDesignContent(body: JSONObject): DesignContent =
    DesignContent(
        width = body.getInt("width"),
        height = body.getInt("height"),
        elements = body.getJSONArray("elements").objects().map { it.designElement() },
    )

internal fun parseDataContent(body: JSONObject): DataContent =
    DataContent(
        columns = body.getJSONArray("columns").strings(),
        rows =
            body.getJSONArray("rows").arrays().map { row ->
                (0 until row.length()).map { index -> jsonDataValue(row.opt(index)) }
            },
        chart = body.optJSONObject("chart")?.let(::parseChart),
        query = body.optText("query"),
        view = body.optText("view", "table"),
        table = body.optJSONObject("table")?.let(::parseTableSettings) ?: TableSettings(),
    )

private fun parseDocBlock(block: JSONObject): DocBlock {
    val kind = block.getString("kind")
    return DocBlock(
        kind = kind,
        text = block.optText(docBlockTextKey(kind)),
        level = block.optInt("level", 1),
        language = block.optText("language"),
        url = block.optText("url"),
        headers = block.optJSONArray("headers")?.strings().orEmpty(),
        rows =
            block
                .optJSONArray("rows")
                ?.arrays()
                ?.map { it.strings() }
                .orEmpty(),
    )
}

private fun parseSlide(slide: JSONObject): SlideData =
    SlideData(
        title = slide.getString("title"),
        body = slide.optJSONArray("body")?.strings().orEmpty(),
        notes = slide.optText("notes"),
        elements =
            slide
                .optJSONArray("elements")
                ?.objects()
                ?.map { it.designElement() }
                .orEmpty(),
        id = slide.optText("id"),
    )

private fun parseSheet(sheet: JSONObject): SheetData =
    SheetData(
        name = sheet.getString("name"),
        rows = sheet.getJSONArray("rows").arrays().map { it.strings() },
        formulas =
            sheet
                .optJSONArray("formulas")
                ?.objects()
                ?.map(::parseFormula)
                .orEmpty(),
        cellFormats =
            sheet
                .optJSONArray("cell_formats")
                ?.objects()
                ?.map(::parseCellFormat)
                .orEmpty(),
    )

private fun parseFormula(formula: JSONObject): FormulaData =
    FormulaData(
        cell = formula.getString("cell"),
        expression = formula.getString("expression"),
    )

private fun parseCellFormat(format: JSONObject): CellFormatData =
    CellFormatData(
        cell = format.getString("cell"),
        kind = format.getString("kind"),
        format = format.optText("format").takeIf(String::isNotEmpty),
    )

private fun parseChart(chart: JSONObject): ChartData =
    ChartData(
        kind = chart.optText("kind", "bar"),
        x = chart.optText("x"),
        y = chart.optText("y"),
        title = chart.optText("title"),
    )

private fun parseTableSettings(table: JSONObject): TableSettings =
    TableSettings(
        visibleColumns = table.optJSONArray("visible_columns")?.strings().orEmpty(),
        sortColumn = table.optText("sort_column").takeIf(String::isNotEmpty),
        descending = table.optBoolean("descending"),
    )

private fun jsonDataValue(value: Any?): DataValue =
    DataValue(
        type =
            when (value) {
                null, JSONObject.NULL -> DataType.Null
                is Boolean -> DataType.Boolean
                is Number -> DataType.Number
                else -> DataType.Text
            },
        text = if (value == null || value == JSONObject.NULL) "" else value.toString(),
    )

private fun JSONObject.designElement(): DesignElementData =
    DesignElementData(
        kind = getString("kind"),
        x = getDouble("x").toFloat(),
        y = getDouble("y").toFloat(),
        width = getDouble("width").toFloat(),
        height = getDouble("height").toFloat(),
        text = optText("text").takeIf(String::isNotEmpty),
        fill = optText("fill").takeIf(String::isNotEmpty),
        path = optText("path").takeIf(String::isNotEmpty),
        source = optText("source").takeIf(String::isNotEmpty),
        id = optText("id"),
    )

/** Code blocks keep their text in "code" and images keep their alt text in "alt". */
private fun docBlockTextKey(kind: String): String =
    when (kind) {
        "code" -> "code"
        "image" -> "alt"
        else -> "text"
    }

/** A JSON null reads as [fallback]. Android's optString would return the text "null". */
private fun JSONObject.optText(
    name: String,
    fallback: String = "",
): String = if (isNull(name)) fallback else optString(name, fallback)

private fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

private fun JSONArray.arrays(): List<JSONArray> = (0 until length()).map { getJSONArray(it) }

private fun JSONArray.strings(): List<String> = (0 until length()).map { getString(it) }
