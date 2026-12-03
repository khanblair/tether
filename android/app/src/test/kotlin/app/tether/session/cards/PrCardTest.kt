package app.tether.session.cards

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PrCardTest {
    @Test
    fun open_pull_request_with_checks_and_comments_is_parsed() {
        val card =
            parsePrCard(
                """
                {"number":12,"url":"https://github.com/acme/app/pull/12","title":"Ship it",
                 "state":"open","head":"feature/x","base":"main",
                 "checks":[{"status":"completed","conclusion":"success"},
                            {"status":"completed","conclusion":"failure"},
                            {"status":"in_progress","conclusion":null}],
                 "comments":{"count":2,"latest":[]}}
                """.replace("\n", "").replace(" ", ""),
            )

        assertEquals(PrState.Open, card?.state)
        assertEquals(CheckSummary(1, 1, 1), card?.checks)
        assertEquals(2, card?.comments)
    }

    @Test
    fun draft_and_merged_states_are_supported() {
        assertEquals(PrState.Draft, parsePrCard("{\"state\":\"open\",\"draft\":true}")?.state)
        assertEquals(PrState.Merged, parsePrCard("{\"state\":\"merged\"}")?.state)
    }

    @Test
    fun missing_optional_fields_are_hidden_and_malformed_text_is_rejected() {
        val card = parsePrCard("{\"number\":4,\"state\":\"closed\"}")
        assertEquals(null, card?.base)
        assertEquals(null, card?.checks)
        assertNull(parsePrCard("{\"number\":0}"))
    }
}
