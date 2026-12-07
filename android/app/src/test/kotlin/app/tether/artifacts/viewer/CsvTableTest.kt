package app.tether.artifacts.viewer

import org.junit.Assert.assertEquals
import org.junit.Test

class CsvTableTest {
    @Test
    fun a_quoted_field_keeps_its_commas() {
        assertEquals(
            listOf(listOf("name", "town"), listOf("Ada", "Kampala, Uganda")),
            parseCsv("name,town\nAda,\"Kampala, Uganda\"\n"),
        )
    }

    @Test
    fun a_doubled_quote_is_one_quote_inside_a_field() {
        assertEquals(
            listOf(listOf("say \"hi\"", "ok")),
            parseCsv("\"say \"\"hi\"\"\",ok"),
        )
    }

    @Test
    fun empty_fields_stay_in_place() {
        assertEquals(
            listOf(listOf("a", "", "c"), listOf("", "", "")),
            parseCsv("a,,c\n,,"),
        )
    }

    @Test
    fun a_trailing_newline_adds_no_empty_row() {
        assertEquals(listOf(listOf("a", "b")), parseCsv("a,b\n"))
        assertEquals(listOf(listOf("a", "b")), parseCsv("a,b"))
    }

    @Test
    fun crlf_ends_a_row_like_lf() {
        assertEquals(
            listOf(listOf("x", "y"), listOf("1", "2")),
            parseCsv("x,y\r\n1,2\r\n"),
        )
    }

    @Test
    fun a_quoted_field_may_hold_a_line_break() {
        assertEquals(
            listOf(listOf("first line\nsecond line", "next")),
            parseCsv("\"first line\nsecond line\",next"),
        )
    }

    @Test
    fun empty_text_has_no_rows() {
        assertEquals(emptyList<List<String>>(), parseCsv(""))
    }
}
