package app.tether.settings.mcp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SecretField
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSpace
import app.tether.providers.firstText
import kotlinx.coroutines.launch

/** Each action of the import sheet. The sheet holds no state of its own. */
private data class ImportMcpConfigCallbacks(
    val onPasteChange: (String) -> Unit,
    val onPreview: () -> Unit,
    val onEditConfig: () -> Unit,
    val onValueChange: (String, String) -> Unit,
    val onImport: () -> Unit,
    val onDismissProblem: () -> Unit,
)

/** The import sheet with its view model. It collects the state and passes each action down. */
@Composable
fun ImportMcpConfigRoute(
    viewModel: ImportMcpConfigViewModel,
    onDone: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    ImportMcpConfigSheet(
        state = state,
        callbacks =
            ImportMcpConfigCallbacks(
                onPasteChange = viewModel::onPasteChange,
                onPreview = viewModel::preview,
                onEditConfig = viewModel::editConfig,
                onValueChange = viewModel::onValueChange,
                onImport = viewModel::importConfig,
                onDismissProblem = viewModel::dismissProblem,
            ),
        onDone = onDone,
    )
}

/**
 * The import sheet. It shows one step at a time: paste, preview, importing, then the results.
 * The sheet cannot be closed while the import runs.
 */
@Composable
private fun ImportMcpConfigSheet(
    state: ImportMcpConfigUiState,
    callbacks: ImportMcpConfigCallbacks,
    onDone: () -> Unit,
) {
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    val paste: ((String) -> Unit) -> Unit = { apply ->
        scope.launch { clipboard.firstText()?.let(apply) }
    }
    TetherSheet(
        title = stringResource(R.string.mcp_import_title),
        onDismiss = { if (state.step != McpImportStep.Importing) onDone() },
    ) {
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            when (state.step) {
                McpImportStep.Paste ->
                    PasteStep(state, callbacks) { paste(callbacks.onPasteChange) }
                McpImportStep.Preview ->
                    state.preview?.let { preview ->
                        PreviewStep(preview, state, callbacks) { name ->
                            paste { callbacks.onValueChange(name, it) }
                        }
                    }
                McpImportStep.Importing ->
                    Text(
                        text = stringResource(R.string.mcp_import_importing),
                        style = MaterialTheme.typography.bodySmall,
                        color = TetherTheme.colors.text2,
                    )
                McpImportStep.Done -> DoneStep(state.results, onDone)
            }
        }
    }
}

/** The paste step: the config text, the note on keys, and the Preview action. */
@Composable
private fun PasteStep(
    state: ImportMcpConfigUiState,
    callbacks: ImportMcpConfigCallbacks,
    onPaste: () -> Unit,
) {
    IntroText()
    state.previewProblem?.let {
        InlineBanner(
            text = stringResource(R.string.mcp_import_preview_failed),
            tone = BannerTone.Danger,
            actionLabel = stringResource(R.string.mcp_dismiss),
            onAction = callbacks.onDismissProblem,
        )
    }
    TetherTextField(
        value = state.pastedText,
        onValueChange = callbacks.onPasteChange,
        modifier = Modifier.fillMaxWidth(),
        enabled = !state.previewing,
        label = { Text(text = stringResource(R.string.mcp_import_paste_label)) },
        placeholder = {
            Text(
                text = stringResource(R.string.mcp_import_paste_placeholder),
                style = TetherTheme.mono,
                color = TetherTheme.colors.text3,
            )
        },
        textStyle = TetherTheme.mono,
        singleLine = false,
        minLines = PASTE_MIN_LINES,
        maxLines = PASTE_MAX_LINES,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None),
    )
    SecondaryButton(
        label = stringResource(R.string.mcp_add_paste),
        onClick = onPaste,
        modifier = Modifier.fillMaxWidth(),
        enabled = !state.previewing,
    )
    PrimaryButton(
        label = stringResource(R.string.mcp_import_preview),
        onClick = callbacks.onPreview,
        modifier = Modifier.fillMaxWidth(),
        enabled = state.canPreview,
        loading = state.previewing,
    )
    if (state.previewing) {
        Text(
            text = stringResource(R.string.mcp_import_previewing),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
    }
}

/**
 * The preview step: each server with its notes and problem, one secret field per variable, then
 * the Import action. [onPasteValue] reads the clipboard into one variable's field.
 */
@Composable
private fun PreviewStep(
    preview: McpImportPreview,
    state: ImportMcpConfigUiState,
    callbacks: ImportMcpConfigCallbacks,
    onPasteValue: (String) -> Unit,
) {
    state.importProblem?.let {
        InlineBanner(
            text = stringResource(R.string.mcp_import_failed),
            tone = BannerTone.Danger,
            actionLabel = stringResource(R.string.mcp_dismiss),
            onAction = callbacks.onDismissProblem,
        )
    }
    if (preview.servers.isEmpty()) {
        InlineBanner(
            text = stringResource(R.string.mcp_import_no_servers),
            tone = BannerTone.Warning,
        )
    } else {
        ListGroup {
            preview.servers.forEachIndexed { index, server ->
                if (index > 0) {
                    HorizontalDivider(
                        thickness = TetherBorder.hairline,
                        color = TetherTheme.colors.line,
                    )
                }
                PreviewServerRow(server)
            }
        }
    }
    if (preview.variables.isNotEmpty()) {
        Text(
            text = stringResource(R.string.mcp_import_values_title),
            style = MaterialTheme.typography.titleSmall,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.mcp_import_values_body),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        preview.variables.forEach { name ->
            SecretField(
                value = state.values[name].orEmpty(),
                onValueChange = { callbacks.onValueChange(name, it) },
                label = name,
                revealed = false,
                onToggleReveal = null,
                revealLabel = stringResource(R.string.mcp_add_reveal),
                hideLabel = stringResource(R.string.mcp_add_hide),
                pasteLabel = stringResource(R.string.mcp_add_paste),
                hint = stringResource(R.string.mcp_import_value_hint),
                onPaste = { onPasteValue(name) },
            )
        }
    }
    PrimaryButton(
        label =
            pluralStringResource(
                R.plurals.mcp_import_button,
                preview.validCount,
                preview.validCount,
            ),
        onClick = callbacks.onImport,
        modifier = Modifier.fillMaxWidth(),
        enabled = state.canImport,
    )
    SecondaryButton(
        label = stringResource(R.string.mcp_import_edit_config),
        onClick = callbacks.onEditConfig,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** One server of the preview: name, transport, address, notes, and its problem if any. */
@Composable
private fun PreviewServerRow(server: McpImportServer) {
    Column(
        modifier = Modifier.padding(TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        Text(
            text = server.name,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text,
        )
        Text(
            text = stringResource(R.string.mcp_import_transport, transportLabel(server)),
            style = MaterialTheme.typography.bodySmall,
            color = TetherTheme.colors.text2,
        )
        Text(
            text = server.address,
            style = TetherTheme.mono,
            color = TetherTheme.colors.text2,
        )
        server.notes.forEach { note ->
            Text(
                text = note,
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.text2,
            )
        }
        server.problem?.let { problem ->
            Text(
                text = stringResource(R.string.mcp_import_skipped, problem),
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.danger,
            )
        }
    }
}

/** The Done step: one row per server with what happened to it, then the Done action. */
@Composable
private fun DoneStep(
    results: List<McpImportedRow>,
    onDone: () -> Unit,
) {
    ListGroup {
        results.forEachIndexed { index, row ->
            if (index > 0) {
                HorizontalDivider(
                    thickness = TetherBorder.hairline,
                    color = TetherTheme.colors.line,
                )
            }
            ResultRow(row)
        }
    }
    PrimaryButton(
        label = stringResource(R.string.mcp_import_done),
        onClick = onDone,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** One result: the server name and what the app did with it. */
@Composable
private fun ResultRow(row: McpImportedRow) {
    Column(
        modifier = Modifier.padding(TetherSpace.space3),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        Text(
            text = row.name,
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text,
        )
        when (val outcome = row.outcome) {
            is McpImportOutcome.Connected ->
                Text(
                    text =
                        pluralStringResource(
                            R.plurals.mcp_test_passed,
                            outcome.toolCount,
                            outcome.toolCount,
                        ),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            McpImportOutcome.Failed ->
                Text(
                    text = stringResource(R.string.mcp_import_result_failed),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.danger,
                )
            McpImportOutcome.Saved ->
                Text(
                    text = stringResource(R.string.mcp_import_result_saved),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.text2,
                )
            McpImportOutcome.Skipped ->
                Text(
                    text = stringResource(R.string.mcp_import_result_skipped),
                    style = MaterialTheme.typography.bodySmall,
                    color = TetherTheme.colors.danger,
                )
        }
        row.problem?.let { problem ->
            Text(
                text = problem,
                style = MaterialTheme.typography.bodySmall,
                color = TetherTheme.colors.danger,
            )
        }
    }
}

/** The transport word shown to the person. */
@Composable
private fun transportLabel(server: McpImportServer): String =
    if (server.isStdio) {
        stringResource(R.string.mcp_import_transport_stdio)
    } else {
        stringResource(R.string.mcp_import_transport_http)
    }

/** The one-line purpose of the sheet and the note on where keys go. */
@Composable
private fun IntroText() {
    Text(
        text = stringResource(R.string.mcp_import_intro),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    Text(
        text = stringResource(R.string.mcp_import_secret_note),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
}

private const val PASTE_MIN_LINES = 6
private const val PASTE_MAX_LINES = 12
