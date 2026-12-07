package app.tether.artifacts

import org.json.JSONArray
import org.json.JSONObject

/** Typed editor data. JSON appears only where the Kotlin UI crosses the Rust gateway. */
sealed interface ArtifactContent {
    val kind: ArtifactKind

    fun toJson(): String

    companion object {
        fun blank(
            kind: ArtifactKind,
            sheetName: String,
            columnName: String,
        ): ArtifactContent =
            when (kind) {
                ArtifactKind.Docs, ArtifactKind.Text ->
                    DocContent(
                        listOf(DocBlock("paragraph", "")),
                    )
                ArtifactKind.Slides -> SlideContent(listOf(SlideData("", emptyList(), "")))
                ArtifactKind.Sheets ->
                    SheetContent(
                        listOf(SheetData(sheetName, listOf(listOf("")))),
                    )
                ArtifactKind.Design ->
                    DesignContent(DEFAULT_DESIGN_WIDTH, DEFAULT_DESIGN_HEIGHT, emptyList())
                ArtifactKind.Data -> DataContent(listOf(columnName), emptyList(), null)
            }

        fun fromJson(json: String): ArtifactContent {
            val envelope = JSONObject(json)
            val body = envelope.getJSONObject("content")
            return when (envelope.getString("type")) {
                "docs" -> parseDocContent(body)
                "slides" -> parseSlideContent(body)
                "sheets" -> parseSheetContent(body)
                "design" -> parseDesignContent(body)
                "data" -> parseDataContent(body)
                else -> error("Unknown artifact payload type")
            }
        }

        fun preview(json: String): String =
            runCatching {
                when (val content = fromJson(json)) {
                    is DocContent ->
                        content.blocks.take(PREVIEW_LINES).joinToString("\n") { it.text }
                    is SlideContent ->
                        content.slides.take(PREVIEW_LINES).joinToString(" · ") { it.title }
                    is SheetContent ->
                        content.sheets
                            .firstOrNull()
                            ?.rows
                            ?.take(PREVIEW_LINES)
                            ?.joinToString("\n") {
                                it.joinToString(" · ")
                            }.orEmpty()
                    is DesignContent -> "${content.width} × ${content.height}"
                    is DataContent -> content.columns.joinToString(" · ")
                }
            }.getOrDefault("")
    }
}

data class DocBlock(
    val kind: String,
    val text: String,
    val level: Int = 1,
    val language: String = "",
    val url: String = "",
    val headers: List<String> = emptyList(),
    val rows: List<List<String>> = emptyList(),
)

data class DocContent(
    val blocks: List<DocBlock>,
) : ArtifactContent {
    override val kind = ArtifactKind.Docs

    override fun toJson(): String =
        envelope(
            "docs",
            JSONObject().put(
                "blocks",
                JSONArray().apply {
                    blocks.forEach { block ->
                        put(
                            JSONObject().put("kind", block.kind).apply {
                                when (block.kind) {
                                    "heading" -> put("level", block.level).put("text", block.text)
                                    "code" ->
                                        put(
                                            "language",
                                            block.language,
                                        ).put("code", block.text)
                                    "image" -> put("alt", block.text).put("url", block.url)
                                    "link" -> put("text", block.text).put("url", block.url)
                                    "table" ->
                                        put(
                                            "headers",
                                            JSONArray(block.headers),
                                        ).put("rows", block.rows.toJsonRows())
                                    else -> put("text", block.text)
                                }
                            },
                        )
                    }
                },
            ),
        )
}

data class SlideData(
    val title: String,
    val body: List<String>,
    val notes: String,
    val elements: List<DesignElementData> = emptyList(),
    val id: String =
        java.util.UUID
            .randomUUID()
            .toString(),
)

data class SlideContent(
    val slides: List<SlideData>,
) : ArtifactContent {
    override val kind = ArtifactKind.Slides

    override fun toJson(): String =
        envelope(
            "slides",
            JSONObject().put(
                "slides",
                JSONArray().apply {
                    slides.forEach { slide ->
                        put(
                            JSONObject()
                                .put(
                                    "id",
                                    slide.id,
                                ).put("title", slide.title)
                                .put("body", JSONArray(slide.body))
                                .put("notes", slide.notes)
                                .put("elements", slide.elements.toJson()),
                        )
                    }
                },
            ),
        )
}

data class FormulaData(
    val cell: String,
    val expression: String,
)

data class CellFormatData(
    val cell: String,
    val kind: String,
    val format: String? = null,
)

data class SheetData(
    val name: String,
    val rows: List<List<String>>,
    val formulas: List<FormulaData> = emptyList(),
    val cellFormats: List<CellFormatData> = emptyList(),
)

data class SheetContent(
    val sheets: List<SheetData>,
) : ArtifactContent {
    override val kind = ArtifactKind.Sheets

    override fun toJson(): String =
        envelope(
            "sheets",
            JSONObject().put(
                "sheets",
                JSONArray().apply {
                    sheets.forEach { sheet ->
                        put(
                            JSONObject()
                                .put("name", sheet.name)
                                .put("rows", sheet.rows.toJsonRows())
                                .put(
                                    "formulas",
                                    JSONArray().apply {
                                        sheet.formulas.forEach { formula ->
                                            put(
                                                JSONObject()
                                                    .put(
                                                        "cell",
                                                        formula.cell,
                                                    ).put("expression", formula.expression),
                                            )
                                        }
                                    },
                                ).put(
                                    "cell_formats",
                                    JSONArray().apply {
                                        sheet.cellFormats.forEach { format ->
                                            put(
                                                JSONObject()
                                                    .put("cell", format.cell)
                                                    .put("kind", format.kind)
                                                    .put(
                                                        "format",
                                                        format.format ?: JSONObject.NULL,
                                                    ),
                                            )
                                        }
                                    },
                                ),
                        )
                    }
                },
            ),
        )
}

data class DesignElementData(
    val kind: String,
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
    val text: String? = null,
    val fill: String? = null,
    val path: String? = null,
    val source: String? = null,
    val id: String =
        java.util.UUID
            .randomUUID()
            .toString(),
)

data class DesignContent(
    val width: Int,
    val height: Int,
    val elements: List<DesignElementData>,
) : ArtifactContent {
    override val kind = ArtifactKind.Design

    override fun toJson(): String =
        envelope(
            "design",
            JSONObject()
                .put("width", width)
                .put("height", height)
                .put("elements", elements.toJson()),
        )
}

enum class DataType { Text, Number, Boolean, Null }

data class DataValue(
    val type: DataType,
    val text: String,
) {
    fun jsonValue(): Any =
        when (type) {
            DataType.Text -> text
            DataType.Number -> text.toDoubleOrNull() ?: text
            DataType.Boolean -> text.equals("true", ignoreCase = true)
            DataType.Null -> JSONObject.NULL
        }
}

data class ChartData(
    val kind: String,
    val x: String,
    val y: String,
    val title: String,
)

data class TableSettings(
    val visibleColumns: List<String> = emptyList(),
    val sortColumn: String? = null,
    val descending: Boolean = false,
)

data class DataContent(
    val columns: List<String>,
    val rows: List<List<DataValue>>,
    val chart: ChartData?,
    val query: String = "",
    val view: String = "table",
    val table: TableSettings = TableSettings(),
) : ArtifactContent {
    override val kind = ArtifactKind.Data

    override fun toJson(): String =
        envelope(
            "data",
            JSONObject()
                .put("columns", JSONArray(columns))
                .put(
                    "rows",
                    JSONArray().apply {
                        rows.forEach { row ->
                            put(JSONArray().apply { row.forEach { put(it.jsonValue()) } })
                        }
                    },
                ).put(
                    "chart",
                    chart?.let {
                        JSONObject()
                            .put("kind", it.kind)
                            .put("x", it.x)
                            .put("y", it.y)
                            .put("title", it.title)
                    } ?: JSONObject.NULL,
                ).put("query", query)
                .put("view", view)
                .put(
                    "table",
                    JSONObject()
                        .put("visible_columns", JSONArray(table.visibleColumns))
                        .put("sort_column", table.sortColumn ?: JSONObject.NULL)
                        .put("descending", table.descending),
                ),
        )
}

private fun envelope(
    type: String,
    content: JSONObject,
): String = JSONObject().put("type", type).put("content", content).toString()

private fun List<List<String>>.toJsonRows(): JSONArray =
    JSONArray().apply {
        this@toJsonRows.forEach { put(JSONArray(it)) }
    }

private fun List<DesignElementData>.toJson(): JSONArray =
    JSONArray().apply {
        this@toJson.forEach { element ->
            put(
                JSONObject()
                    .put(
                        "id",
                        element.id,
                    ).put("kind", element.kind)
                    .put("x", element.x)
                    .put("y", element.y)
                    .put("width", element.width)
                    .put("height", element.height)
                    .put("text", element.text)
                    .put("fill", element.fill)
                    .put("path", element.path)
                    .put("source", element.source),
            )
        }
    }

internal const val DEFAULT_DESIGN_WIDTH = 800
internal const val DEFAULT_DESIGN_HEIGHT = 600
private const val PREVIEW_LINES = 3
