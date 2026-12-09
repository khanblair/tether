package app.tether.session

import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MarkdownInlineTest {
    @Test fun inlineCodeLosesItsBackticksAndGetsAMonoSpan() {
        val result = inlineMarkdown("Open `index.html` now")
        val span = result.spanStyles.single()

        assertEquals("Open index.html now", result.text)
        assertEquals(5, span.start)
        assertEquals(15, span.end)
        assertEquals(FontFamily.Monospace, span.item.fontFamily)
    }

    @Test fun markersInsideCodeStayPlain() {
        val result = inlineMarkdown("`**not bold**`")
        val span = result.spanStyles.single()

        assertEquals("**not bold**", result.text)
        assertNull(span.item.fontWeight)
    }

    @Test fun unclosedBacktickStaysVisible() {
        assertEquals("`open and more", inlineMarkdown("`open and more").text)
    }

    @Test fun emptyCodeSpanStaysVisible() {
        assertEquals("a `` b", inlineMarkdown("a `` b").text)
    }

    @Test fun italicNeedsTextTouchingBothDelimiters() {
        val result = inlineMarkdown("an *em* word")
        val span = result.spanStyles.single()

        assertEquals("an em word", result.text)
        assertEquals(3, span.start)
        assertEquals(5, span.end)
        assertEquals(FontStyle.Italic, span.item.fontStyle)
    }

    @Test fun spacedAsteriskIsArithmeticNotItalic() {
        val result = inlineMarkdown("2 * 3 * 4")

        assertEquals("2 * 3 * 4", result.text)
        assertEquals(0, result.spanStyles.size)
    }

    @Test fun boldInsideTextIsStyled() {
        val result = inlineMarkdown("A **bold** word")
        val span = result.spanStyles.single()

        assertEquals("A bold word", result.text)
        assertEquals(FontWeight.Bold, span.item.fontWeight)
    }

    @Test fun linkShowsOnlyItsTextUnderlined() {
        val result = inlineMarkdown("See [the docs](https://example.com/docs) today")
        val span = result.spanStyles.single()

        assertEquals("See the docs today", result.text)
        assertEquals(TextDecoration.Underline, span.item.textDecoration)
    }

    @Test fun linkWithSpacedUrlStaysPlain() {
        assertEquals("[a](b c)", inlineMarkdown("[a](b c)").text)
    }

    @Test fun unfinishedSyntaxStaysPlain() {
        assertEquals("**bo", inlineMarkdown("**bo").text)
        assertEquals("[text](", inlineMarkdown("[text](").text)
        assertEquals("[text](http", inlineMarkdown("[text](http").text)
    }

    @Test fun codeAndBoldInOneLineBothApply() {
        val result = inlineMarkdown("`a` **b**")

        assertEquals("a b", result.text)
        assertEquals(2, result.spanStyles.size)
    }

    @Test fun customStylesAreUsed() {
        val styles = InlineStyles(code = SpanStyle(fontWeight = FontWeight.Light))
        val result = inlineMarkdown("`x`", styles)
        val span = result.spanStyles.single()

        assertEquals(FontWeight.Light, span.item.fontWeight)
    }

    @Test fun doubleTildesStrikeTheTextThrough() {
        val result = inlineMarkdown("a ~~gone~~ b")
        val span = result.spanStyles.single()

        assertEquals("a gone b", result.text)
        assertEquals(TextDecoration.LineThrough, span.item.textDecoration)
    }

    @Test fun anUnclosedStrikeStaysPlainWhileStreaming() {
        assertEquals("a ~~gone", inlineMarkdown("a ~~gone").text)
    }

    @Test fun aLinkWithoutAHandlerIsNotClickable() {
        val result = inlineMarkdown("See [the docs](https://example.com/docs) today")

        assertEquals("See the docs today", result.text)
        assertEquals(0, result.getLinkAnnotations(0, result.length).size)
    }

    @Test fun aLinkWithAHandlerIsClickableWithItsUrlAsTheTag() {
        val result = inlineMarkdown("See [Auth](vault-note:2) now", InlineStyles(onLink = {}))
        val link = result.getLinkAnnotations(0, result.length).single()
        val annotation = link.item as LinkAnnotation.Clickable

        assertEquals("See Auth now", result.text)
        assertEquals(4, link.start)
        assertEquals(8, link.end)
        assertEquals("vault-note:2", annotation.tag)
    }

    @Test fun aHandlerReceivesTheUrlWhenTheLinkIsTapped() {
        val taps = mutableListOf<String>()
        val result = inlineMarkdown("[a](vault-note:0)", InlineStyles(onLink = { taps += it }))
        val annotation = result.getLinkAnnotations(0, result.length).single().item

        (annotation as LinkAnnotation.Clickable).linkInteractionListener?.onClick(annotation)
        assertEquals(listOf("vault-note:0"), taps)
    }

    private fun linkedUrls(text: String): List<String> {
        val result = inlineMarkdown(text, InlineStyles(onLink = {}))
        return result
            .getLinkAnnotations(0, result.length)
            .map { (it.item as LinkAnnotation.Clickable).tag }
    }

    @Test fun aBareWebAddressWithAHandlerIsClickable() {
        val text = "Live at https://example.com/app now"
        val result = inlineMarkdown(text, InlineStyles(onLink = {}))
        val link = result.getLinkAnnotations(0, result.length).single()

        assertEquals(text, result.text)
        assertEquals(8, link.start)
        assertEquals(31, link.end)
        assertEquals(listOf("https://example.com/app"), linkedUrls(text))
    }

    @Test fun aBareLocalAddressIsClickable() {
        assertEquals(
            listOf("http://localhost:5173/"),
            linkedUrls("Preview: http://localhost:5173/ is up"),
        )
    }

    @Test fun aBareWebAddressWithoutAHandlerStaysPlain() {
        val result = inlineMarkdown("Live at https://example.com/app")

        assertEquals("Live at https://example.com/app", result.text)
        assertEquals(0, result.getLinkAnnotations(0, result.length).size)
    }

    @Test fun trailingPunctuationStaysOutsideABareAddress() {
        assertEquals(listOf("https://a.dev/x"), linkedUrls("Open https://a.dev/x."))
        assertEquals(listOf("https://a.dev/x"), linkedUrls("Open https://a.dev/x, then go"))
        assertEquals(listOf("https://a.dev/x"), linkedUrls("Is it https://a.dev/x?"))
    }

    @Test fun aClosingBracketWithoutAnOpenerLeavesTheAddress() {
        assertEquals(listOf("https://a.dev/x"), linkedUrls("(see https://a.dev/x)"))
        assertEquals(
            listOf("https://en.wikipedia.org/wiki/Vite_(tool)"),
            linkedUrls("https://en.wikipedia.org/wiki/Vite_(tool)"),
        )
    }

    @Test fun aSchemeInsideAWordIsNotAnAddress() {
        assertEquals(emptyList<String>(), linkedUrls("nothttps://a.dev and https://"))
    }

    @Test fun aBoldAddressKeepsTheStarsOutsideTheLink() {
        assertEquals(listOf("https://a.dev"), linkedUrls("**https://a.dev**"))
    }

    @Test fun aBareAddressInsideCodeIsNotALink() {
        assertEquals(emptyList<String>(), linkedUrls("run `curl https://a.dev` now"))
    }

    @Test fun aMarkdownLinkKeepsItsLabelAndIsNotLinkedTwice() {
        assertEquals(listOf("https://a.dev"), linkedUrls("[the site](https://a.dev)"))
    }
}
