package app.tether.artifacts

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SessionArtifactProposalTest {
    @Test
    fun plainTextBecomesDocsParagraph() {
        val draft = sessionArtifactProposal(ArtifactKind.Docs, "Plan", "  First line\nSecond  ")

        assertEquals(DocContent(listOf(DocBlock("paragraph", "First line\nSecond"))), draft)
    }

    @Test
    fun plainTextBecomesOneSlideWithNonBlankLines() {
        val draft =
            sessionArtifactProposal(ArtifactKind.Slides, "Launch", "Point one\n\nPoint two\n")

        val slide = (draft as SlideContent).slides.single()
        assertEquals("Launch", slide.title)
        assertEquals(listOf("Point one", "Point two"), slide.body)
        assertEquals("", slide.notes)
    }

    @Test
    fun plainTextBecomesSheetRowsSplitOnCommas() {
        val draft = sessionArtifactProposal(ArtifactKind.Sheets, "Budget", "a, b\nc,d")

        assertEquals(
            SheetContent(
                listOf(SheetData("Budget", listOf(listOf("a", "b"), listOf("c", "d")))),
            ),
            draft,
        )
    }

    @Test
    fun sheetNameIsCutToThirtyOneCharactersAndBlankTitleFallsBack() {
        val long = sessionArtifactProposal(ArtifactKind.Sheets, "x".repeat(40), "1")
        val blank = sessionArtifactProposal(ArtifactKind.Sheets, "  ", "1")

        assertEquals("x".repeat(31), (long as SheetContent).sheets.single().name)
        assertEquals("Sheet 1", (blank as SheetContent).sheets.single().name)
    }

    @Test
    fun plainTextBecomesDesignTextElement() {
        val draft = sessionArtifactProposal(ArtifactKind.Design, "Poster", "Hello design")
        val design = draft as DesignContent

        assertEquals(800, design.width)
        assertEquals(600, design.height)
        val element = design.elements.single()
        assertEquals("text", element.kind)
        assertEquals("Hello design", element.text)
        assertEquals("#202020", element.fill)
    }

    @Test
    fun plainTextBecomesDataTableWithPaddedRows() {
        val draft = sessionArtifactProposal(ArtifactKind.Data, "Sales", "1,2,3\n4")

        val data = draft as DataContent
        assertEquals(listOf("Column 1", "Column 2", "Column 3"), data.columns)
        assertEquals(
            listOf(
                listOf(
                    DataValue(DataType.Text, "1"),
                    DataValue(DataType.Text, "2"),
                    DataValue(DataType.Text, "3"),
                ),
                listOf(
                    DataValue(DataType.Text, "4"),
                    DataValue(DataType.Null, ""),
                    DataValue(DataType.Null, ""),
                ),
            ),
            data.rows,
        )
        assertEquals(null, data.chart)
    }

    @Test
    fun matchingStructuredJsonIsUsedAsIs() {
        val saved =
            DocContent(
                listOf(
                    DocBlock("heading", "Title", level = 2),
                    DocBlock("paragraph", "Body"),
                ),
            )

        val draft = sessionArtifactProposal(ArtifactKind.Docs, "Ignored", saved.toJson())

        assertEquals(saved, draft)
    }

    @Test
    fun structuredJsonOfAnotherKindFallsBackToPlainText() {
        val json = DocContent(listOf(DocBlock("paragraph", "Body"))).toJson()

        val draft = sessionArtifactProposal(ArtifactKind.Data, "Ignored", json)

        val data = draft as DataContent
        val firstCell =
            data.rows
                .single()
                .first()
                .text
        assertTrue(firstCell.startsWith("{\"type\":\"docs\""))
    }

    @Test
    fun blankTextDoesNotCrashForAnyKind() {
        ArtifactKind.entries.forEach { kind ->
            val draft = sessionArtifactProposal(kind, "", "   ")

            assertEquals(kind, draft.kind)
        }
    }
}
