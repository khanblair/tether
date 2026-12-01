package app.tether.storage.retention

import app.tether.storage.HISTORY_RETENTION_OPTIONS
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RetentionRulesTest {
    @Test
    fun every_rewind_day_count_has_its_own_label() {
        assertEquals(RetentionPeriod.Days7, checkpointPeriod(7))
        assertEquals(RetentionPeriod.Days14, checkpointPeriod(14))
        assertEquals(RetentionPeriod.Days30, checkpointPeriod(30))
        assertEquals(RetentionPeriod.Days90, checkpointPeriod(90))
        assertEquals(RetentionPeriod.Forever, checkpointPeriod(0))
    }

    @Test
    fun a_rewind_day_count_outside_the_options_has_no_label() {
        assertNull(checkpointPeriod(365))
    }

    @Test
    fun ninety_days_reads_as_three_months_for_chat_history() {
        assertEquals(RetentionPeriod.Months3, historyPeriod(90))
        assertEquals(RetentionPeriod.Months6, historyPeriod(180))
        assertEquals(RetentionPeriod.Year1, historyPeriod(365))
        assertEquals(RetentionPeriod.Forever, historyPeriod(0))
    }

    @Test
    fun a_history_day_count_outside_the_options_has_no_label() {
        assertNull(historyPeriod(30))
    }

    @Test
    fun history_choices_show_for_ever_first_then_the_shorter_periods() {
        assertEquals(listOf(0, 365, 180, 90), historyChoicesInOrder())
    }

    @Test
    fun the_history_order_keeps_every_saved_option() {
        assertEquals(HISTORY_RETENTION_OPTIONS.sorted(), historyChoicesInOrder().sorted())
    }

    @Test
    fun any_fixed_period_is_shorter_than_for_ever() {
        assertTrue(isShorterChoice(candidate = 90, current = 0))
        assertTrue(isShorterChoice(candidate = 7, current = 0))
    }

    @Test
    fun for_ever_is_never_shorter_than_a_fixed_period() {
        assertFalse(isShorterChoice(candidate = 0, current = 90))
        assertFalse(isShorterChoice(candidate = 0, current = 0))
    }

    @Test
    fun a_smaller_day_count_is_shorter_and_a_larger_one_is_not() {
        assertTrue(isShorterChoice(candidate = 30, current = 90))
        assertFalse(isShorterChoice(candidate = 90, current = 30))
    }

    @Test
    fun the_same_choice_is_not_shorter() {
        assertFalse(isShorterChoice(candidate = 30, current = 30))
    }

    @Test
    fun a_storage_failure_keeps_its_reason() {
        val error = StorageFailureException(StorageFailure.Busy)

        assertEquals(StorageFailure.Busy, storageFailureOf(error))
    }

    @Test
    fun any_other_error_is_a_generic_failure() {
        assertEquals(StorageFailure.Other, storageFailureOf(IllegalStateException("boom")))
    }
}
