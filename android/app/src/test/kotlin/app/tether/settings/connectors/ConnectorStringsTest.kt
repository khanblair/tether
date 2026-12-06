package app.tether.settings.connectors

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class ConnectorStringsTest {
    /** Every field of [ConnectorStrings], by name, so the tests can compare them one by one. */
    private fun ConnectorStrings.fields(): Map<String, Any?> =
        mapOf(
            "title" to title,
            "setupSteps" to setupSteps,
            "setupNote" to setupNote,
            "tokenPlaceholder" to tokenPlaceholder,
            "tokenNeeded" to tokenNeeded,
            "pairSend" to pairSend,
            "serviceSwitch" to serviceSwitch,
            "removeKept" to removeKept,
            "loading" to loading,
            "errorBadToken" to errorBadToken,
            "errorConflict" to errorConflict,
            "errorUnknown" to errorUnknown,
            "listChecking" to listChecking,
            "listNotSetUp" to listNotSetUp,
            "listConnected" to listConnected,
        )

    @Test
    fun telegram_and_discord_have_different_titles() {
        assertNotEquals(
            ChatConnectorKind.Telegram.strings().title,
            ChatConnectorKind.Discord.strings().title,
        )
    }

    @Test
    fun telegram_has_three_setup_steps_and_no_setup_note() {
        val strings = ChatConnectorKind.Telegram.strings()

        assertEquals(3, strings.setupSteps.size)
        assertNull(strings.setupNote)
    }

    @Test
    fun discord_has_three_setup_steps_and_a_setup_note() {
        val strings = ChatConnectorKind.Discord.strings()

        assertEquals(3, strings.setupSteps.size)
        assertNotNull(strings.setupNote)
    }

    @Test
    fun only_the_allowed_fields_match_between_telegram_and_discord() {
        val telegram = ChatConnectorKind.Telegram.strings().fields()
        val discord = ChatConnectorKind.Discord.strings().fields()

        val matching = telegram.keys.filter { telegram[it] == discord[it] }.toSet()

        assertEquals(ALLOWED_SHARED_FIELDS, matching)
    }

    private companion object {
        /**
         * Fields that may hold the same resource for both kinds. Every field has its own words
         * today, so none is allowed. Add a name here only when a shared string is intended.
         */
        val ALLOWED_SHARED_FIELDS: Set<String> = emptySet()
    }
}
