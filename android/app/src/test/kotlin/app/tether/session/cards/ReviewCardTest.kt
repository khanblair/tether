package app.tether.session.cards

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReviewCardTest {
    @Test
    fun findings_are_ordered_error_warning_note() {
        val review =
            parseReviewCard(
                """
                {"kind":"review","summary":"Needs work","findings":[
                  {"severity":"info","file":"README.md","line":3,"text":"Note"},
                  {"severity":"block","file":"src/a.kt","line":8,"text":"Error"},
                  {"severity":"warn","file":"src/b.kt","line":4,"text":"Warning"}
                ],"model":"openai / gpt","truncated":false}
                """.trimIndent(),
            )

        assertEquals(
            listOf(ReviewSeverity.Error, ReviewSeverity.Warning, ReviewSeverity.Note),
            review?.findings?.map(ReviewFindingCardModel::severity),
        )
    }

    @Test
    fun malformed_or_unrelated_text_is_not_a_review() {
        assertNull(parseReviewCard("not json"))
        assertNull(parseReviewCard("{\"kind\":\"note\",\"summary\":\"x\"}"))
    }

    @Test
    fun invalid_finding_rows_are_ignored() {
        val review =
            parseReviewCard(
                """
                {"kind":"review","summary":"Clean","findings":[
                  {"severity":"warn","file":"","line":0,"text":"bad"}
                ]}
                """.trimIndent(),
            )

        assertEquals(emptyList<ReviewFindingCardModel>(), review?.findings)
    }
}
