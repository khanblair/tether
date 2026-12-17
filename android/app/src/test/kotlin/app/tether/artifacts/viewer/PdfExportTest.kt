package app.tether.artifacts.viewer

import org.junit.Assert.assertEquals
import org.junit.Test

/** Tests the page grouping and the line cutting of the PDF layout. */
class PdfExportTest {
    @Test
    fun no_blocks_make_no_pages() {
        assertEquals(emptyList<List<Int>>(), paginate(emptyList(), 100f))
    }

    @Test
    fun several_small_blocks_share_one_page() {
        assertEquals(listOf(listOf(0, 1, 2)), paginate(listOf(10f, 20f, 30f), 100f))
    }

    @Test
    fun a_block_that_spills_starts_the_next_page() {
        assertEquals(listOf(listOf(0), listOf(1, 2)), paginate(listOf(60f, 50f, 30f), 100f))
    }

    @Test
    fun a_block_taller_than_a_page_sits_alone() {
        val pages = paginate(listOf(30f, 250f, 20f), 100f)
        assertEquals(listOf(listOf(0), listOf(1), listOf(2)), pages)
    }

    @Test
    fun lines_are_cut_where_the_next_line_would_pass_the_limit() {
        assertEquals(listOf(0..1, 2..2), splitLines(listOf(0f, 10f, 20f, 30f), 20f))
    }

    @Test
    fun a_line_taller_than_the_limit_still_gets_its_own_range() {
        assertEquals(listOf(0..0, 1..1), splitLines(listOf(0f, 50f, 100f), 20f))
    }
}
