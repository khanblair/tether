package app.tether.search

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The heading of one group: its name as a heading for TalkBack, a small spinner while a source of
 * the group is still searching, and "Could not finish" when a source failed.
 */
@Composable
fun SearchSectionHeader(section: SearchSection) {
    val loadingText = stringResource(R.string.search_loading)
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        Text(
            text = stringResource(groupLabelRes(section.group)),
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text3,
            modifier = Modifier.semantics { heading() },
        )
        if (section.loading) {
            CircularProgressIndicator(
                modifier =
                    Modifier
                        .size(TetherSize.iconXs)
                        .semantics { contentDescription = loadingText },
                color = TetherTheme.colors.text3,
                strokeWidth = TetherBorder.inputFocus,
            )
        }
        if (section.failed) {
            Text(
                text = stringResource(R.string.search_failed),
                style = MaterialTheme.typography.labelMedium,
                color = TetherTheme.colors.danger,
            )
        }
    }
}
