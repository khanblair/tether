package app.tether.settings.connectors

import androidx.annotation.StringRes
import app.tether.R

/**
 * The words one chat connector shows. Every field is a string resource id, so the screen reads
 * the words of its kind and nothing else. [setupNote] is null when the connector needs no note.
 */
internal data class ConnectorStrings(
    @StringRes val title: Int,
    val setupSteps: List<Int>,
    @StringRes val setupNote: Int?,
    @StringRes val tokenPlaceholder: Int,
    @StringRes val tokenNeeded: Int,
    @StringRes val pairSend: Int,
    @StringRes val serviceSwitch: Int,
    @StringRes val removeKept: Int,
    @StringRes val loading: Int,
    @StringRes val errorBadToken: Int,
    @StringRes val errorConflict: Int,
    @StringRes val errorUnknown: Int,
    @StringRes val listChecking: Int,
    @StringRes val listNotSetUp: Int,
    @StringRes val listConnected: Int,
)

/** The words for this connector. Telegram keeps the strings it has always shown. */
internal fun ChatConnectorKind.strings(): ConnectorStrings =
    when (this) {
        ChatConnectorKind.Telegram ->
            ConnectorStrings(
                title = R.string.connectors_telegram_title,
                setupSteps =
                    listOf(
                        R.string.connectors_step_open,
                        R.string.connectors_step_new,
                        R.string.connectors_step_copy,
                    ),
                setupNote = null,
                tokenPlaceholder = R.string.connectors_token_placeholder,
                tokenNeeded = R.string.connectors_token_needed,
                pairSend = R.string.connectors_pair_send,
                serviceSwitch = R.string.connectors_service_switch,
                removeKept = R.string.connectors_remove_detail_kept,
                loading = R.string.connectors_loading,
                errorBadToken = R.string.connectors_error_bad_token,
                errorConflict = R.string.connectors_error_conflict,
                errorUnknown = R.string.connectors_error_unknown,
                listChecking = R.string.connectors_telegram_checking,
                listNotSetUp = R.string.connectors_telegram_not_set_up,
                listConnected = R.string.connectors_telegram_connected,
            )
        ChatConnectorKind.Discord ->
            ConnectorStrings(
                title = R.string.connectors_discord_title,
                setupSteps =
                    listOf(
                        R.string.connectors_discord_step_portal,
                        R.string.connectors_discord_step_server,
                        R.string.connectors_discord_step_copy,
                    ),
                setupNote = R.string.connectors_discord_setup_note,
                tokenPlaceholder = R.string.connectors_discord_token_placeholder,
                tokenNeeded = R.string.connectors_discord_token_needed,
                pairSend = R.string.connectors_discord_pair_send,
                serviceSwitch = R.string.connectors_discord_service_switch,
                removeKept = R.string.connectors_discord_remove_kept,
                loading = R.string.connectors_discord_loading,
                errorBadToken = R.string.connectors_discord_error_bad_token,
                errorConflict = R.string.connectors_discord_error_conflict,
                errorUnknown = R.string.connectors_discord_error_unknown,
                listChecking = R.string.connectors_discord_checking,
                listNotSetUp = R.string.connectors_discord_not_set_up,
                listConnected = R.string.connectors_discord_connected,
            )
    }
