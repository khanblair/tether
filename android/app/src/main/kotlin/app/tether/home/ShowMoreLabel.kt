package app.tether.home

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R

/** The label of a Show more row: "Show 5 more" while collapsed, "Show less" while open. */
@Composable
internal fun showMoreLabel(
    open: Boolean,
    hidden: Int,
): String =
    if (open) {
        stringResource(R.string.show_less)
    } else {
        pluralStringResource(R.plurals.show_more_count, hidden, hidden)
    }
