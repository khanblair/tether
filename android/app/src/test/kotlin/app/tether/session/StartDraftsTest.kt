package app.tether.session

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StartDraftsTest {
    @Test
    fun a_draft_is_taken_once() {
        val drafts = StartDrafts()
        drafts.put("s1", "Fix the login test")

        assertEquals(FirstMessage("Fix the login test"), drafts.take("s1"))
        assertNull(drafts.take("s1"))
    }

    @Test
    fun a_draft_belongs_to_its_session() {
        val drafts = StartDrafts()
        drafts.put("s1", "one")
        drafts.put("s2", "two")

        assertEquals(FirstMessage("two"), drafts.take("s2"))
        assertEquals(FirstMessage("one"), drafts.take("s1"))
    }

    @Test
    fun a_blank_draft_is_not_kept() {
        val drafts = StartDrafts()
        drafts.put("s1", "   ")

        assertNull(drafts.take("s1"))
    }

    @Test
    fun a_session_with_no_draft_takes_nothing() {
        assertNull(StartDrafts().take("missing"))
    }

    @Test
    fun an_empty_message_is_not_kept() {
        val drafts = StartDrafts()
        drafts.put("s1", FirstMessage(text = " ", images = emptyList()))

        assertNull(drafts.take("s1"))
    }

    @Test
    fun a_message_with_only_text_has_no_images() {
        assertEquals(emptyList<ImageDraft>(), FirstMessage("hello").images)
    }
}
