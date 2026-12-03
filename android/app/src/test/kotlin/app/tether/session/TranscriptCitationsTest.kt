package app.tether.session

import app.tether.core.generated.CitationView
import org.junit.Assert.assertEquals
import org.junit.Test

class TranscriptCitationsTest {
    @Test
    fun chipsKeepHttpsSourcesAndTheirDomains() {
        val chips =
            citationChips(
                listOf(
                    CitationView("A very long title", "https://docs.example.test/a"),
                    CitationView("Bad", "http://example.test/b"),
                    CitationView("Also bad", "not a url"),
                ),
            )

        assertEquals(
            listOf(
                CitationChipUi(
                    "A very long title",
                    "docs.example.test",
                    "https://docs.example.test/a",
                ),
            ),
            chips,
        )
    }

    @Test
    fun emptyOrInvalidSourcesHideTheRow() {
        assertEquals(
            emptyList<CitationChipUi>(),
            citationChips(listOf(CitationView("", "https://example.test"))),
        )
    }
}
