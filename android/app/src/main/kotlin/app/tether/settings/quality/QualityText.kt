package app.tether.settings.quality

import androidx.annotation.StringRes
import app.tether.R

/** The sentence for a failure. Every value is listed, so a new one needs words to show. */
@StringRes
internal fun QualityFailure.messageRes(): Int =
    when (this) {
        QualityFailure.NotFound -> R.string.quality_error_not_found
        QualityFailure.Unavailable -> R.string.quality_error_unavailable
        QualityFailure.SaveUnsupported -> R.string.quality_error_save_unsupported
        QualityFailure.Unknown -> R.string.quality_error_unknown
    }

/** The sentence for a limit the core would refuse. */
@StringRes
internal fun QualityInputError.messageRes(): Int =
    when (this) {
        QualityInputError.Empty -> R.string.quality_error_empty
        QualityInputError.NotWhole -> R.string.quality_error_not_whole
        QualityInputError.OutOfRange -> R.string.quality_error_range
    }
