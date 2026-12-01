package app.tether.storage

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ConfirmDestructiveSheetTest {
    @Test
    fun an_exact_match_confirms() {
        assertTrue(isConfirmed("my-app", "my-app"))
    }

    @Test
    fun surrounding_spaces_in_the_typed_text_are_trimmed() {
        assertTrue(isConfirmed("  my-app \n", "my-app"))
    }

    @Test
    fun the_match_is_case_sensitive() {
        assertFalse(isConfirmed("My-App", "my-app"))
    }

    @Test
    fun a_different_or_empty_text_does_not_confirm() {
        assertFalse(isConfirmed("my-ap", "my-app"))
        assertFalse(isConfirmed("", "my-app"))
    }

    @Test
    fun no_required_text_always_confirms() {
        assertTrue(isConfirmed("", null))
        assertTrue(isConfirmed("anything", null))
    }

    @Test
    fun confirm_is_off_while_busy_or_blocked_and_cancel_is_a_separate_concern() {
        assertFalse(confirmEnabledFor(busy = true, blocked = false, typed = "x", required = "x"))
        assertFalse(confirmEnabledFor(busy = false, blocked = true, typed = "x", required = "x"))
        assertFalse(confirmEnabledFor(busy = false, blocked = false, typed = "", required = "x"))
        assertTrue(confirmEnabledFor(busy = false, blocked = false, typed = "x", required = "x"))
        assertTrue(confirmEnabledFor(busy = false, blocked = false, typed = "", required = null))
    }
}
