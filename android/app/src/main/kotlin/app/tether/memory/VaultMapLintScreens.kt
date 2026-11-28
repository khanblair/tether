package app.tether.memory

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/** The vault's Map tab: the core's text rendering of the notes around the start note. */
@Composable
fun VaultMapScreen(
    viewModel: VaultMapViewModel,
    onOpenTab: (VaultTab) -> Unit,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    VaultPage(
        title = stringResource(R.string.vault_map_title),
        selected = VaultTab.Map,
        onOpenTab,
        onBack,
    ) {
        state.problem?.let {
            InlineBanner(text = stringResource(it.messageRes()), tone = BannerTone.Danger)
        }
        if (state.loading) return@VaultPage
        if (state.problem == AreaProblem.NotFound) {
            Text(
                text = stringResource(R.string.vault_map_index_hint),
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text2,
            )
        }
        if (state.lines.isEmpty()) {
            Text(
                text = stringResource(R.string.vault_map_empty),
                style = MaterialTheme.typography.bodyLarge,
                color = TetherTheme.colors.text2,
            )
        } else {
            MapLines(lines = state.lines)
        }
    }
}

@Composable
private fun MapLines(lines: List<String>) {
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(TetherRadius.md))
                .background(TetherTheme.colors.surfaceSunken)
                .padding(TetherSpace.space3),
    ) {
        lines.forEach { line ->
            Text(text = line, style = TetherTheme.monoSmall, color = TetherTheme.colors.text)
        }
    }
}

/**
 * The vault's Lint tab: orphan notes, unresolved links, and invalid notes. A link opens the note
 * that holds it. An invalid note opens in the editor, so it can be repaired.
 */
@Composable
fun VaultLintScreen(
    viewModel: VaultLintViewModel,
    onOpen: (String) -> Unit,
    onOpenTab: (VaultTab) -> Unit,
    onBack: () -> Unit,
    onRepair: (String) -> Unit = onOpen,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    VaultPage(
        title = stringResource(R.string.vault_lint_title),
        selected = VaultTab.Lint,
        onOpenTab,
        onBack,
    ) {
        state.problem?.let {
            InlineBanner(text = stringResource(it.messageRes()), tone = BannerTone.Danger)
        }
        if (state.loading) return@VaultPage
        SectionTitle(text = stringResource(R.string.vault_lint_orphans, state.orphans.size))
        LintGroup(items = state.orphans) { path ->
            ListRow(title = path, onClick = { onOpen(path) })
        }
        SectionTitle(text = stringResource(R.string.vault_lint_unresolved, state.unresolved.size))
        LintGroup(items = state.unresolved) { link ->
            ListRow(
                title = link.from,
                subtitle = stringResource(R.string.vault_lint_link_target, link.target),
                onClick = { onOpen(link.from) },
            )
        }
        SectionTitle(text = stringResource(R.string.vault_lint_invalid, state.invalid.size))
        if (state.invalid.isNotEmpty()) {
            Hint(R.string.vault_lint_repair_hint)
        }
        LintGroup(items = state.invalid) { note ->
            ListRow(title = note.path, subtitle = note.reason, onClick = { onRepair(note.path) })
        }
    }
}

/** One lint check's rows in a bordered group, or "None" when the check found nothing. */
@Composable
private fun <T> LintGroup(
    items: List<T>,
    row: @Composable (T) -> Unit,
) {
    if (items.isEmpty()) {
        Hint(R.string.vault_lint_none)
        return
    }
    val shape = RoundedCornerShape(TetherRadius.md)
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(TetherTheme.colors.surface)
                .border(TetherBorder.hairline, TetherTheme.colors.line, shape),
    ) {
        items.forEachIndexed { index, item ->
            if (index > 0) {
                HorizontalDivider(
                    color = TetherTheme.colors.line,
                    thickness = TetherBorder.hairline,
                )
            }
            row(item)
        }
    }
}

@Composable
private fun Hint(textRes: Int) {
    Text(
        text = stringResource(textRes),
        style = MaterialTheme.typography.bodyLarge,
        color = TetherTheme.colors.text2,
    )
}

/** The frame the Map and Lint tabs share: a top bar, the tabs, then the content. */
@Composable
private fun VaultPage(
    title: String,
    selected: VaultTab,
    onOpenTab: (VaultTab) -> Unit,
    onBack: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = { TetherTopBar(title = title, navigationIcon = { BackButton(onBack) }) },
    ) { padding ->
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .padding(padding)
                    .verticalScroll(rememberScrollState())
                    .padding(TetherSpace.space4),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                modifier = Modifier.widthIn(max = TetherSize.transcriptMax).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
            ) {
                VaultTabs(selected = selected, onSelect = onOpenTab)
                content()
            }
        }
    }
}
