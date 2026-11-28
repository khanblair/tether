package app.tether.memory

import app.tether.memory.BodyPart.BodyLink
import app.tether.memory.BodyPart.BodyText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class NoteMarkdownTest {
    private val missing = "%1\$s (note not found)"

    private fun link(
        label: String,
        resolved: Boolean = true,
    ) = BodyLink(
        target = label,
        heading = null,
        label = label,
        resolved = resolved,
        resolvedPath = if (resolved) "$label.md" else null,
    )

    @Test
    fun text_only_body_stays_as_it_is() {
        val parts = listOf(BodyText("## Title\n\n**bold** and `code`"))

        assertEquals("## Title\n\n**bold** and `code`", noteToMarkdown(parts, missing))
    }

    @Test
    fun a_resolved_link_becomes_a_markdown_link_to_its_index() {
        val parts = listOf(BodyText("See "), link("Auth design"), BodyText("."))

        assertEquals("See [Auth design](vault-note:1).", noteToMarkdown(parts, missing))
    }

    @Test
    fun brackets_and_whitespace_runs_leave_the_label() {
        val parts = listOf(link("[Odd]  label\n here"))

        assertEquals("[Odd label here](vault-note:0)", noteToMarkdown(parts, missing))
    }

    @Test
    fun a_missing_link_becomes_plain_text_from_the_format() {
        val parts = listOf(BodyText("See "), link("Gone", resolved = false))

        assertEquals("See Gone (note not found)", noteToMarkdown(parts, missing))
    }

    @Test
    fun consecutive_links_keep_their_own_indexes() {
        val parts = listOf(link("One"), link("Two"), link("Gone", resolved = false), link("Three"))

        assertEquals(
            "[One](vault-note:0)[Two](vault-note:1)Gone (note not found)[Three](vault-note:3)",
            noteToMarkdown(parts, missing),
        )
    }

    @Test
    fun an_empty_list_gives_an_empty_body() {
        assertEquals("", noteToMarkdown(emptyList(), missing))
    }

    @Test
    fun linkAt_finds_the_link_at_the_index_in_the_url() {
        val first = link("One")
        val parts = listOf(BodyText("x"), first)

        assertSame(first, linkAt(parts, "vault-note:1"))
    }

    @Test
    fun linkAt_ignores_text_parts_and_bad_urls() {
        val parts = listOf(BodyText("x"), link("One"))

        assertNull(linkAt(parts, "vault-note:0"))
        assertNull(linkAt(parts, "vault-note:9"))
        assertNull(linkAt(parts, "vault-note:-1"))
        assertNull(linkAt(parts, "vault-note:abc"))
        assertNull(linkAt(parts, "https://example.com"))
    }
}
