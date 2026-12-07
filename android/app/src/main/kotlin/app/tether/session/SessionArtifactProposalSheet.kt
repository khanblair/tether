package app.tether.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.ArtifactGateway
import app.tether.artifacts.ArtifactKind
import app.tether.artifacts.ArtifactTextField
import app.tether.artifacts.EDITOR_KINDS
import app.tether.artifacts.sessionArtifactProposal
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListRow
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSpace
import kotlinx.coroutines.launch

/** The person reviews the type, title, and source text before a session reply is saved. */
@Composable
internal fun SessionArtifactProposalSheet(
    gateway: ArtifactGateway,
    text: String,
    sourceProjectId: String?,
    sourceSessionId: String,
    onDismiss: () -> Unit,
    onSaved: (String) -> Unit,
) {
    var kind by remember(text) { mutableStateOf(ArtifactKind.Docs) }
    var title by remember(text) { mutableStateOf(proposalTitle(text)) }
    var body by remember(text) { mutableStateOf(text) }
    var saving by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    TetherSheet(title = stringResource(R.string.artifacts_review_proposal), onDismiss = onDismiss) {
        Column(
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            if (failed) {
                InlineBanner(
                    text = stringResource(R.string.artifacts_action_failed),
                    tone = BannerTone.Danger,
                )
            }
            Text(stringResource(R.string.artifacts_proposal_type), color = TetherTheme.colors.text2)
            ProposalKindRows(selected = kind, onSelect = { kind = it })
            ArtifactTextField(title, {
                title = it
            }, stringResource(R.string.artifacts_editor_title), Modifier.fillMaxWidth())
            ArtifactTextField(
                body,
                {
                    body = it
                },
                stringResource(
                    R.string.artifacts_proposal_content,
                ),
                Modifier.fillMaxWidth(),
                singleLine = false,
            )
            val canSave = title.isNotBlank() && body.isNotBlank()
            PrimaryButton(
                label = stringResource(R.string.artifacts_confirm_save),
                onClick = {
                    if (saving || !canSave) return@PrimaryButton
                    saving = true
                    failed = false
                    scope.launch {
                        runCatching {
                            gateway.create(
                                kind,
                                title.trim(),
                                sessionArtifactProposal(kind, title.trim(), body).toJson(),
                                sourceProjectId,
                                sourceSessionId,
                            )
                        }.onSuccess { onSaved(it.id) }.onFailure { failed = true }
                        saving = false
                    }
                },
                enabled = canSave,
                loading = saving,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun ProposalKindRows(
    selected: ArtifactKind,
    onSelect: (ArtifactKind) -> Unit,
) {
    EDITOR_KINDS.forEach { candidate ->
        ListRow(
            title = stringResource(kindLabel(candidate)),
            subtitle =
                if (candidate == selected) {
                    stringResource(R.string.artifacts_proposal_selected)
                } else {
                    null
                },
            onClick = { onSelect(candidate) },
        )
    }
}

private fun kindLabel(kind: ArtifactKind): Int =
    when (kind) {
        ArtifactKind.Docs -> R.string.artifacts_docs
        ArtifactKind.Slides -> R.string.artifacts_slides
        ArtifactKind.Sheets -> R.string.artifacts_sheets
        ArtifactKind.Design -> R.string.artifacts_design
        ArtifactKind.Data -> R.string.artifacts_data
        ArtifactKind.Text -> R.string.artifacts_text
    }

/** The first line of the reply, cut short, or "Untitled" when that line is blank. */
private fun proposalTitle(text: String): String =
    text
        .lineSequence()
        .firstOrNull()
        ?.take(PROPOSAL_TITLE_LIMIT)
        .orEmpty()
        .ifBlank { DEFAULT_PROPOSAL_TITLE }

private const val PROPOSAL_TITLE_LIMIT = 60
private const val DEFAULT_PROPOSAL_TITLE = "Untitled"
