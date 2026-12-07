package app.tether.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.artifacts.ArtifactFormat
import app.tether.artifacts.ArtifactTextField
import app.tether.artifacts.TextArtifactGateway
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherSheet
import app.tether.design.tokens.TetherSpace
import kotlinx.coroutines.launch

/** The person reviews the title and the text before a session reply is saved as a document. */
@Composable
internal fun SessionArtifactProposalSheet(
    gateway: TextArtifactGateway,
    text: String,
    sourceProjectId: String?,
    sourceSessionId: String,
    onDismiss: () -> Unit,
    onSaved: (String) -> Unit,
) {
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
                                title.trim(),
                                ArtifactFormat.Document,
                                body,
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
