package app.tether.nav

import org.junit.Assert.assertEquals
import org.junit.Test

class FilesRoutesTest {
    @Test
    fun the_review_line_becomes_a_query() {
        assertEquals("?line=42", lineQuery(42))
    }

    @Test
    fun no_line_target_adds_no_query() {
        assertEquals("", lineQuery(null))
    }
}
