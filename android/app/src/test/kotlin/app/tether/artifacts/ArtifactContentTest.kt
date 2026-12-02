package app.tether.artifacts

import org.junit.Assert.assertEquals
import org.junit.Test

class ArtifactContentTest {
    @Test
    fun docsRoundTripWithEveryBlockKind() {
        val docs =
            DocContent(
                listOf(
                    DocBlock("paragraph", "Intro text"),
                    DocBlock("heading", "Section", level = 2),
                    DocBlock("code", "fun main() = Unit", language = "kotlin"),
                    DocBlock("image", "Logo", url = "https://example.com/a.png"),
                    DocBlock("link", "Docs", url = "https://example.com/docs"),
                    DocBlock(
                        "table",
                        "",
                        headers = listOf("Name", "Qty"),
                        rows = listOf(listOf("Bolt", "4"), listOf("Nut", "9")),
                    ),
                ),
            )

        assertEquals(docs, ArtifactContent.fromJson(docs.toJson()))
    }

    @Test
    fun slidesRoundTripWithAnElement() {
        val slides =
            SlideContent(
                listOf(
                    SlideData(
                        title = "Launch",
                        body = listOf("One", "Two"),
                        notes = "Say hello",
                        elements =
                            listOf(
                                DesignElementData(
                                    kind = "rect",
                                    x = 40.5f,
                                    y = 60f,
                                    width = 300f,
                                    height = 120f,
                                    fill = "#ff0000",
                                    id = "el-1",
                                ),
                            ),
                        id = "slide-1",
                    ),
                ),
            )

        assertEquals(slides, ArtifactContent.fromJson(slides.toJson()))
    }

    @Test
    fun sheetsRoundTripWithFormulaAndCellFormat() {
        val sheets =
            SheetContent(
                listOf(
                    SheetData(
                        name = "Budget",
                        rows = listOf(listOf("2", "3", "5"), listOf("x", "y", "z")),
                        formulas = listOf(FormulaData("C1", "=A1+B1")),
                        cellFormats = listOf(CellFormatData("C1", "number", "0.00")),
                    ),
                ),
            )

        assertEquals(sheets, ArtifactContent.fromJson(sheets.toJson()))
    }

    @Test
    fun designRoundTripWithEveryElementType() {
        val design =
            DesignContent(
                width = 800,
                height = 600,
                elements =
                    listOf(
                        element("rect", 0f, 0f, id = "r"),
                        element("ellipse", 10f, 10f, id = "e"),
                        element("path", 20f, 20f, path = "M 0 0 L 10 10", id = "p"),
                        element("text", 30f, 30f, text = "Label", id = "t"),
                        element(
                            "image",
                            40f,
                            40f,
                            source = "data:image/png;base64,AAAA",
                            id = "i",
                        ),
                    ),
            )

        assertEquals(design, ArtifactContent.fromJson(design.toJson()))
    }

    @Test
    fun dataRoundTripWithQueryAndChart() {
        val data =
            DataContent(
                columns = listOf("city", "pop", "active", "note"),
                rows =
                    listOf(
                        listOf(
                            DataValue(DataType.Text, "Kampala"),
                            DataValue(DataType.Number, "2.5"),
                            DataValue(DataType.Boolean, "true"),
                            DataValue(DataType.Null, ""),
                        ),
                        listOf(
                            DataValue(DataType.Text, "Gulu"),
                            DataValue(DataType.Number, "-1.25"),
                            DataValue(DataType.Boolean, "false"),
                            DataValue(DataType.Text, "north"),
                        ),
                    ),
                chart = ChartData("bar", "city", "pop", "Population"),
                query = "pop > 0",
                view = "chart",
                table =
                    TableSettings(
                        visibleColumns = listOf("city", "pop"),
                        sortColumn = "pop",
                        descending = true,
                    ),
            )

        assertEquals(data, ArtifactContent.fromJson(data.toJson()))
    }

    private fun element(
        kind: String,
        x: Float,
        y: Float,
        text: String? = null,
        path: String? = null,
        source: String? = null,
        id: String,
    ): DesignElementData =
        DesignElementData(
            kind = kind,
            x = x,
            y = y,
            width = 100f,
            height = 50f,
            text = text,
            fill = "#202020",
            path = path,
            source = source,
            id = id,
        )

    @Test
    fun nullsFromTheCoreReadAsEmptyNotAsTheWordNull() {
        val json =
            """
            {"type":"design","content":{"width":100,"height":80,"elements":[
              {"id":"a","kind":"rect","x":1,"y":2,"width":3,"height":4,
               "text":null,"fill":null,"path":null,"source":null}
            ]}}
            """.trimIndent()

        val design = ArtifactContent.fromJson(json) as DesignContent

        val element = design.elements.single()
        assertEquals(null, element.text)
        assertEquals(null, element.fill)
        assertEquals(null, element.path)
        assertEquals(null, element.source)
    }
}
