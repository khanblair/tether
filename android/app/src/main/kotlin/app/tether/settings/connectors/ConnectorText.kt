package app.tether.settings.connectors

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.home.relativeTime
import app.tether.home.text

/**
 * The sentence for a failure, in the words of [kind]. Every value is listed, so a new one needs
 * words to show. Offline and Busy use the shared sentences.
 */
@StringRes
internal fun ConnectorFailure.messageRes(kind: ChatConnectorKind): Int =
    when (this) {
        ConnectorFailure.BadToken -> kind.strings().errorBadToken
        ConnectorFailure.Offline -> R.string.connectors_error_offline
        ConnectorFailure.Conflict -> kind.strings().errorConflict
        ConnectorFailure.Busy -> R.string.connectors_error_busy
        ConnectorFailure.Unknown -> kind.strings().errorUnknown
    }

/**
 * The one-line service status, in this order: no token yet, the service off, the last error, the
 * last poll, then running. [kind] picks the words of the error sentence.
 */
@Composable
internal fun serviceLine(
    kind: ChatConnectorKind,
    status: ConnectorStatus,
    nowMs: Long,
): String {
    val error = status.lastError
    val lastPoll = status.lastPollMs
    return when {
        !status.configured -> stringResource(R.string.connectors_service_needs_token)
        !status.serviceOn -> stringResource(R.string.connectors_service_off)
        error != null -> stringResource(error.messageRes(kind))
        lastPoll != null ->
            stringResource(
                R.string.connectors_service_last_poll,
                relativeTime(nowMs, lastPoll).text(),
            )
        else -> stringResource(R.string.connectors_service_running)
    }
}
