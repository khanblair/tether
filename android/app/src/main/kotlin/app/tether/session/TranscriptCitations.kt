package app.tether.session

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import app.tether.R
import app.tether.core.generated.CitationView
import app.tether.design.TetherTheme
import app.tether.design.components.TetherChip
import app.tether.design.tokens.TetherSpace
import java.net.URI

/** A source chip shown below an assistant response. Bad or non-HTTPS URLs are omitted. */
@Composable
internal fun CitationSources(sources: List<CitationView>) {
    val chips = citationChips(sources)
    if (chips.isEmpty()) return
    val context = LocalContext.current
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
        Text(
            text = stringResource(R.string.composer_sources),
            style = MaterialTheme.typography.labelMedium,
            color = TetherTheme.colors.text2,
        )
        LazyRow(horizontalArrangement = Arrangement.spacedBy(TetherSpace.space1)) {
            itemsIndexed(chips) { index, chip ->
                TetherChip(
                    label = "${index + 1}. ${chip.title} · ${chip.domain}",
                    onClick = {
                        context.startActivity(Intent(Intent.ACTION_VIEW, chip.url.toUri()))
                    },
                )
            }
        }
    }
}

internal data class CitationChipUi(
    val title: String,
    val domain: String,
    val url: String,
)

internal fun citationChips(sources: List<CitationView>): List<CitationChipUi> =
    sources.mapNotNull { source ->
        val uri = runCatching { URI(source.url) }.getOrNull()
        val domain = uri?.host?.takeIf { uri.scheme == "https" && it.isNotBlank() }
        val title = source.title.trim().takeIf(String::isNotEmpty)
        if (domain == null || title == null) null else CitationChipUi(title, domain, source.url)
    }
