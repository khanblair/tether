package app.tether.settings.connectors

import androidx.annotation.StringRes
import app.tether.R

/**
 * The sentence for a notice. Every value is listed, so a new one needs words to show.
 */
@StringRes
internal fun GoogleNotice.messageRes(): Int =
    when (this) {
        GoogleNotice.Denied -> R.string.google_notice_denied
        GoogleNotice.Expired -> R.string.google_notice_expired
        GoogleNotice.Offline -> R.string.google_notice_offline
        GoogleNotice.Unknown -> R.string.google_notice_unknown
        GoogleNotice.DisconnectUnconfirmed -> R.string.google_notice_disconnect_unconfirmed
    }

/** The notice that a failed call shows. Every failure has one. */
internal fun GoogleFailure.toNotice(): GoogleNotice =
    when (this) {
        GoogleFailure.Denied -> GoogleNotice.Denied
        GoogleFailure.Expired -> GoogleNotice.Expired
        GoogleFailure.Offline -> GoogleNotice.Offline
        GoogleFailure.Unknown -> GoogleNotice.Unknown
    }
