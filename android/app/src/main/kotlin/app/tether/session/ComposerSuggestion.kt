package app.tether.session

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import app.tether.greeting.Suggestion

/**
 * Hands the text of a new [suggestion] to [onApply] once. The composer stays as it is, so staged
 * photos and the other composer state survive. The version that was current when the composer
 * appeared, or already applied, is skipped, so a rotation does not overwrite what was typed.
 */
@Composable
internal fun ApplySuggestion(
    suggestion: Suggestion,
    onApply: (String) -> Unit,
) {
    var applied by rememberSaveable { mutableIntStateOf(suggestion.version) }
    LaunchedEffect(suggestion.version) {
        if (isNewSuggestion(suggestion.version, applied)) {
            applied = suggestion.version
            onApply(suggestion.text)
        }
    }
}

/** A suggestion is new when its [version] is past the last one the composer took. */
internal fun isNewSuggestion(
    version: Int,
    applied: Int,
): Boolean = version > applied
