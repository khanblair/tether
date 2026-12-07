package app.tether.search

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace

/**
 * The items of the result list: a line when nothing was found, then one section per group. A
 * group with rows that are hidden gets a "Show more" row, which picks that group.
 */
fun LazyListScope.searchResultItems(
    state: GlobalSearchState,
    sections: List<SearchSection>,
    onResult: (SearchResult) -> Unit,
    onShowMore: (SearchGroup) -> Unit,
) {
    if (nothingFound(state, sections)) {
        item(key = "nothing-found") { NothingFoundLines(state.query) }
    }
    sections.forEach { section ->
        sectionItems(section, state.query, onResult, onShowMore)
    }
}

private fun LazyListScope.sectionItems(
    section: SearchSection,
    query: String,
    onResult: (SearchResult) -> Unit,
    onShowMore: (SearchGroup) -> Unit,
) {
    item(key = "head:${section.group.name}") { SearchSectionHeader(section) }
    items(section.rows, key = { it.key }) { row ->
        SearchResultRow(result = row, query = query, onClick = { onResult(row) })
    }
    if (section.hiddenCount > 0) {
        item(key = "more:${section.group.name}") {
            ShowMoreRow(count = section.hiddenCount, onClick = { onShowMore(section.group) })
        }
    }
}

@Composable
private fun NothingFoundLines(query: String) {
    Column(
        modifier = Modifier.padding(horizontal = TetherSpace.space4, vertical = TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        Text(
            text = stringResource(R.string.search_nothing_found, query),
            style = MaterialTheme.typography.bodyLarge,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.search_nothing_detail),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
}

@Composable
private fun ShowMoreRow(
    count: Int,
    onClick: () -> Unit,
) {
    TetherTextButton(
        label = stringResource(R.string.search_show_more, count),
        onClick = onClick,
        modifier = Modifier.padding(horizontal = TetherSpace.space4),
    )
}
