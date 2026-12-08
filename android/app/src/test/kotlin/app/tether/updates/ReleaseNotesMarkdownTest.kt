package app.tether.updates

import app.tether.session.InlineStyles
import app.tether.session.LineKind
import app.tether.session.inlineMarkdown
import app.tether.session.markdownLines
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReleaseNotesMarkdownTest {
    /** The body of release v0.0.26 as GitHub wrote it. */
    private val realBody =
        """
        Install tether-full-v0.0.26.apk on a phone (arm64). SHA256SUMS lists all files.

        ## What's Changed
        * P13: Chat and UI enhancements by @khanblair in https://github.com/khanblair/tether/pull/285


        **Full Changelog**: https://github.com/khanblair/tether/compare/v0.0.25...v0.0.26
        """.trimIndent()

    @Test
    fun aPullRequestUrlBecomesItsNumber() {
        assertEquals(
            "in [#285](https://github.com/khanblair/tether/pull/285)",
            releaseNotesMarkdown("in https://github.com/khanblair/tether/pull/285"),
        )
    }

    @Test
    fun anIssueUrlBecomesItsNumber() {
        assertEquals(
            "[#7](https://github.com/o/r/issues/7)",
            releaseNotesMarkdown("https://github.com/o/r/issues/7"),
        )
    }

    @Test
    fun aCompareUrlBecomesItsRange() {
        assertEquals(
            "[v1.0.0...v1.1.0](https://github.com/o/r/compare/v1.0.0...v1.1.0)",
            releaseNotesMarkdown("https://github.com/o/r/compare/v1.0.0...v1.1.0"),
        )
    }

    @Test
    fun aCommitUrlBecomesItsShortHash() {
        val url = "https://github.com/o/r/commit/0123456789abcdef0123456789abcdef01234567"
        assertEquals("[0123456]($url)", releaseNotesMarkdown(url))
    }

    @Test
    fun aTagUrlBecomesItsTag() {
        assertEquals(
            "[v1.2.3](https://github.com/o/r/releases/tag/v1.2.3)",
            releaseNotesMarkdown("https://github.com/o/r/releases/tag/v1.2.3"),
        )
    }

    @Test
    fun anOtherUrlShowsItsAddressWithoutTheScheme() {
        assertEquals(
            "[example.com/docs](https://www.example.com/docs/)",
            releaseNotesMarkdown("https://www.example.com/docs/"),
        )
    }

    @Test
    fun aLongAddressIsCutToFortyCharacters() {
        val url = "https://example.com/" + "a".repeat(80)
        val label = releaseNotesMarkdown(url).substringAfter('[').substringBefore(']')
        assertEquals(40, label.length)
        assertTrue(label.endsWith("…"))
    }

    @Test
    fun punctuationAfterAUrlStaysOutsideTheLink() {
        assertEquals(
            "see [example.com/a](https://example.com/a).",
            releaseNotesMarkdown("see https://example.com/a."),
        )
    }

    @Test
    fun aUrlInAngleBracketsBecomesALink() {
        assertEquals(
            "[example.com/a](https://example.com/a)",
            releaseNotesMarkdown("<https://example.com/a>"),
        )
    }

    @Test
    fun aMentionLinksToTheProfile() {
        assertEquals(
            "by [@khanblair](https://github.com/khanblair) and [@a-b](https://github.com/a-b)",
            releaseNotesMarkdown("by @khanblair and @a-b"),
        )
    }

    @Test
    fun anEmailAddressIsNotAMention() {
        assertEquals("write to me@example.com", releaseNotesMarkdown("write to me@example.com"))
    }

    @Test
    fun codeSpansAndFencedCodeStayAsWritten() {
        val text = "Run `curl https://example.com @x` now\n```\nhttps://example.com @x\n```"
        assertEquals(text, releaseNotesMarkdown(text))
    }

    @Test
    fun aLinkThatHasTextStaysAsWritten() {
        val text = "See [the docs @home](https://example.com/docs) first"
        assertEquals(text, releaseNotesMarkdown(text))
    }

    @Test
    fun htmlCommentsAreDropped() {
        assertEquals("Fixed a bug", releaseNotesMarkdown("<!-- hidden\nnote -->Fixed a bug"))
    }

    @Test
    fun aRunOfBlankLinesShrinksToOneButCodeKeepsItsBlankLines() {
        assertEquals("a\n\nb", releaseNotesMarkdown("a\n\n\n\nb"))
        val code = "```\nx\n\n\ny\n```"
        assertEquals(code, releaseNotesMarkdown(code))
    }

    @Test
    fun blankNotesStayBlank() {
        assertEquals("", releaseNotesMarkdown("  \n\n "))
    }

    @Test
    fun theRealReleaseBodyBecomesLinkedMarkdown() {
        val expected =
            """
            Install tether-full-v0.0.26.apk on a phone (arm64). SHA256SUMS lists all files.

            ## What's Changed
            * P13: Chat and UI enhancements by [@khanblair](https://github.com/khanblair) in [#285](https://github.com/khanblair/tether/pull/285)

            **Full Changelog**: [v0.0.25...v0.0.26](https://github.com/khanblair/tether/compare/v0.0.25...v0.0.26)
            """.trimIndent()
        assertEquals(expected, releaseNotesMarkdown(realBody))
    }

    @Test
    fun theRealBodyDrawsAHeadingABulletWithTwoTappableLinksAndAFooter() {
        val lines = markdownLines(releaseNotesMarkdown(realBody))
        val kinds = lines.map { it.kind }
        assertTrue(LineKind.HEADING_2 in kinds)
        val bullet = lines.single { it.kind == LineKind.BULLET }
        val tapped = mutableListOf<String>()
        val drawn = inlineMarkdown(bullet.text, InlineStyles(onLink = { tapped += it }))
        assertEquals("P13: Chat and UI enhancements by @khanblair in #285", drawn.text)
        assertEquals(2, drawn.getLinkAnnotations(0, drawn.length).size)
        val footer = lines.last()
        val footerText = inlineMarkdown(footer.text, InlineStyles(onLink = { tapped += it }))
        assertEquals("Full Changelog: v0.0.25...v0.0.26", footerText.text.trim())
    }
}
