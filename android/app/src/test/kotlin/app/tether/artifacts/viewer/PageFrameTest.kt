package app.tether.artifacts.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PageFrameTest {
    private fun srcdoc(framed: String): String =
        framed.substringAfter("srcdoc=\"").substringBefore("\"></iframe>")

    @Test
    fun the_page_is_held_in_one_full_size_frame() {
        val framed = framedPage("<p>hi</p>")
        assertTrue(framed.startsWith("<!DOCTYPE html>"))
        assertEquals(1, Regex("<iframe ").findAll(framed).count())
        assertTrue(framed.contains("position:fixed"))
    }

    @Test
    fun quotes_and_ampersands_are_escaped_so_the_page_comes_back_whole() {
        val html = "<a href=\"x?a=1&b=2\">&amp; \"q\"</a>"
        val attribute = srcdoc(framedPage(html))
        assertTrue(!attribute.contains("\""))
        val decoded = attribute.replace("&quot;", "\"").replace("&amp;", "&")
        assertEquals(html, decoded)
    }

    @Test
    fun the_outer_page_forbids_every_connection() {
        val head = framedPage("<p>hi</p>").substringBefore("</head>")
        assertTrue(head.contains("http-equiv=\"Content-Security-Policy\""))
        assertTrue(head.contains("connect-src 'none'"))
        assertTrue(head.contains("default-src 'none'"))
        assertTrue(!head.contains("http:") && !head.contains("https:") && !head.contains("ws:"))
    }
}
