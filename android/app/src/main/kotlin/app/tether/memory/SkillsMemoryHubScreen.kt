package app.tether.memory

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.shell.BackButton

/**
 * The entry point from Settings and the drawer: links to Memory, Skills, and Vault, and the
 * switches that ask before the agent changes them. The switches read [knowledgeViewModel].
 */
@Composable
fun SkillsMemoryHubScreen(
    onMemory: () -> Unit,
    onSkills: () -> Unit,
    onVault: () -> Unit,
    onBack: () -> Unit,
    knowledgeViewModel: KnowledgeSettingsViewModel,
) {
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(R.string.settings_area_skills_title),
                navigationIcon = { BackButton(onBack) },
            )
        },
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
                ListGroup {
                    ListRow(
                        title = stringResource(R.string.hub_memory_title),
                        subtitle = stringResource(R.string.hub_memory_body),
                        onClick = onMemory,
                    )
                    HorizontalDivider(
                        color = TetherTheme.colors.line,
                        thickness = TetherBorder.hairline,
                    )
                    ListRow(
                        title = stringResource(R.string.hub_skills_title),
                        subtitle = stringResource(R.string.hub_skills_body),
                        onClick = onSkills,
                    )
                    HorizontalDivider(
                        color = TetherTheme.colors.line,
                        thickness = TetherBorder.hairline,
                    )
                    ListRow(
                        title = stringResource(R.string.hub_vault_title),
                        subtitle = stringResource(R.string.hub_vault_body),
                        onClick = onVault,
                    )
                }
                KnowledgeSection(viewModel = knowledgeViewModel)
            }
        }
    }
}

/** The "Agent changes" section: one switch per kind of change that asks first. */
@Composable
private fun KnowledgeSection(viewModel: KnowledgeSettingsViewModel) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        Text(
            text = stringResource(R.string.knowledge_section_title),
            style = MaterialTheme.typography.titleSmall,
            color = TetherTheme.colors.text,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            text = stringResource(R.string.knowledge_section_body),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        ListGroup {
            KnowledgeRow(
                title = stringResource(R.string.knowledge_skills),
                checked = state.settings.skills,
                enabled = !state.loading,
                onChange = { viewModel.toggle(KnowledgeKind.Skills, it) },
            )
            HorizontalDivider(color = TetherTheme.colors.line, thickness = TetherBorder.hairline)
            KnowledgeRow(
                title = stringResource(R.string.knowledge_memory),
                checked = state.settings.memory,
                enabled = !state.loading,
                onChange = { viewModel.toggle(KnowledgeKind.Memory, it) },
            )
            HorizontalDivider(color = TetherTheme.colors.line, thickness = TetherBorder.hairline)
            KnowledgeRow(
                title = stringResource(R.string.knowledge_vault),
                checked = state.settings.vault,
                enabled = !state.loading,
                onChange = { viewModel.toggle(KnowledgeKind.Vault, it) },
            )
        }
        if (state.problem != null) {
            InlineBanner(
                text = stringResource(R.string.knowledge_save_failed),
                tone = BannerTone.Danger,
            )
        }
    }
}

/** One switch row. The switch carries the row title as its accessible label. */
@Composable
private fun KnowledgeRow(
    title: String,
    checked: Boolean,
    enabled: Boolean,
    onChange: (Boolean) -> Unit,
) {
    ListRow(
        title = title,
        trailing = {
            Switch(
                checked = checked,
                onCheckedChange = onChange,
                enabled = enabled,
                modifier = Modifier.semantics { contentDescription = title },
            )
        },
    )
}
