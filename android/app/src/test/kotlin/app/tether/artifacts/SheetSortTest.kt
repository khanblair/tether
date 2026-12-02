package app.tether.artifacts

import org.junit.Assert.assertEquals
import org.junit.Test

class SheetSortTest {
    @Test
    fun sortingMovesFormulasFormatsAndReferencedRows() {
        val sheet =
            SheetData(
                name = "Budget",
                rows = listOf(listOf("B", ""), listOf("A", "")),
                formulas = listOf(FormulaData("B1", "A2")),
                cellFormats = listOf(CellFormatData("B1", "number")),
            )

        val sorted = sheet.sortedByColumn(0)

        assertEquals(listOf("A", "B"), sorted.rows.map { it.first() })
        assertEquals(listOf(FormulaData("B2", "A1")), sorted.formulas)
        assertEquals(listOf(CellFormatData("B2", "number")), sorted.cellFormats)
    }
}
