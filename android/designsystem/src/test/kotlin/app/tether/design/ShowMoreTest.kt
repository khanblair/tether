package app.tether.design

import app.tether.design.components.hiddenBeyond
import app.tether.design.components.limitedTo
import org.junit.Assert.assertEquals
import org.junit.Test

class ShowMoreTest {
    private val rows = (1..10).toList()

    @Test
    fun aCollapsedListShowsItsFirstRows() {
        assertEquals(listOf(1, 2, 3), rows.limitedTo(limit = 3, expanded = false))
    }

    @Test
    fun anExpandedListShowsEveryRow() {
        assertEquals(rows, rows.limitedTo(limit = 3, expanded = true))
    }

    @Test
    fun aListThatFitsIsNeverCut() {
        assertEquals(listOf(1, 2), listOf(1, 2).limitedTo(limit = 2, expanded = false))
        assertEquals(emptyList<Int>(), emptyList<Int>().limitedTo(limit = 2, expanded = false))
    }

    @Test
    fun theHiddenCountIsWhatTheLimitCutsOff() {
        assertEquals(7, rows.hiddenBeyond(3))
        assertEquals(0, rows.hiddenBeyond(10))
        assertEquals(0, rows.hiddenBeyond(12))
    }
}
