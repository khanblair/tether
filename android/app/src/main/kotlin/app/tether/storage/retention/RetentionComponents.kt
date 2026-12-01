package app.tether.storage.retention

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.ChipTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace
import app.tether.storage.StorageFailure

/**
 * The retention choices as chips in a wrapping row. The selected choice has the accent fill, a
 * check icon, and its label, so the choice never depends on color alone. [periodOf] gives the
 * label for each day count, and a day count with no label is left out.
 */
@Composable
fun PeriodChoiceRow(
    choices: List<Int>,
    selectedDays: Int?,
    periodOf: (Int) -> RetentionPeriod?,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        choices.forEach { days ->
            val period = periodOf(days) ?: return@forEach
            val selected = days == selectedDays
            TetherChip(
                label = stringResource(period.labelRes),
                tone = if (selected) ChipTone.Accent else ChipTone.Neutral,
                leadingIcon = if (selected) TetherIcons.CircleCheck else null,
                onClick = { onSelect(days) },
            )
        }
    }
}

/** A danger banner that names a failed storage call. A busy project gets its own line. */
@Composable
fun StorageFailureBanner(
    failure: StorageFailure,
    modifier: Modifier = Modifier,
) {
    val text =
        if (failure == StorageFailure.Busy) {
            stringResource(R.string.storage_retention_busy)
        } else {
            stringResource(R.string.storage_retention_failed)
        }
    InlineBanner(text = text, tone = BannerTone.Danger, modifier = modifier)
}

/** A short line of body text in the secondary color. */
@Composable
fun RetentionNote(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
}
