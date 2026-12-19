package app.tether.settings.mcp

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SecretField
import app.tether.design.components.TetherIconButton
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextField
import app.tether.design.tokens.TetherSpace

/** The stdio add sheet with its view model. */
@Composable
fun AddStdioMcpServerRoute(
    viewModel: AddStdioMcpServerViewModel,
    onDone: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val callbacks =
        remember(viewModel) {
            StdioFormCallbacks(
                onNameChange = viewModel::onNameChange,
                onCommandChange = viewModel::onCommandChange,
                onArgumentsChange = viewModel::onArgumentsChange,
                onEnvironmentNameChange = viewModel::onEnvironmentNameChange,
                onEnvironmentValueChange = viewModel::onEnvironmentValueChange,
                onToggleReveal = viewModel::toggleReveal,
                onAddEnvironment = viewModel::addEnvironment,
                onRemoveEnvironment = viewModel::removeEnvironment,
                onAdd = viewModel::add,
                onDismissProblem = viewModel::dismissProblem,
            )
        }
    AddStdioMcpServerSheet(state, callbacks, onDone)
}

private data class StdioFormCallbacks(
    val onNameChange: (String) -> Unit,
    val onCommandChange: (String) -> Unit,
    val onArgumentsChange: (String) -> Unit,
    val onEnvironmentNameChange: (Int, String) -> Unit,
    val onEnvironmentValueChange: (Int, String) -> Unit,
    val onToggleReveal: (Int) -> Unit,
    val onAddEnvironment: () -> Unit,
    val onRemoveEnvironment: (Int) -> Unit,
    val onAdd: () -> Unit,
    val onDismissProblem: () -> Unit,
)

@Composable
private fun AddStdioMcpServerSheet(
    state: AddStdioMcpServerUiState,
    callbacks: StdioFormCallbacks,
    onDone: () -> Unit,
) {
    val title = if (state.editing) R.string.mcp_stdio_edit_title else R.string.mcp_stdio_add_title
    TetherSheet(title = stringResource(title), onDismiss = onDone) {
        Column(
            modifier =
                Modifier
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            state.problem?.let { problem ->
                InlineBanner(
                    text = stringResource(problem.messageRes()),
                    tone = BannerTone.Danger,
                    actionLabel = stringResource(R.string.mcp_dismiss),
                    onAction = callbacks.onDismissProblem,
                )
            }
            StdioBasics(state, callbacks)
            EnvironmentFields(state, callbacks)
            if (state.addedId == null) {
                StdioSaveButton(state, callbacks.onAdd)
            } else {
                StdioSavedNotice(state, onDone)
            }
        }
    }
}

@Composable
private fun StdioSaveButton(
    state: AddStdioMcpServerUiState,
    onAdd: () -> Unit,
) {
    PrimaryButton(
        label =
            stringResource(
                if (state.editing) R.string.mcp_edit_save else R.string.mcp_add_server,
            ),
        onClick = onAdd,
        modifier = Modifier.fillMaxWidth(),
        enabled = state.canAdd,
        loading = state.adding,
    )
}

/** What shows after a save: the note, the exact command that was saved, and a Done button. */
@Composable
private fun StdioSavedNotice(
    state: AddStdioMcpServerUiState,
    onDone: () -> Unit,
) {
    InlineBanner(
        text =
            stringResource(
                if (state.editing) R.string.mcp_stdio_edit_saved else R.string.mcp_stdio_saved,
            ),
        tone = BannerTone.Success,
    )
    state.displayCommand?.let { command ->
        Text(
            text = stringResource(R.string.mcp_stdio_display_command),
            style = MaterialTheme.typography.labelLarge,
            color = TetherTheme.colors.text,
        )
        Text(text = command, style = TetherTheme.mono, color = TetherTheme.colors.text)
    }
    PrimaryButton(
        label = stringResource(R.string.mcp_add_done),
        onClick = onDone,
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun StdioBasics(
    state: AddStdioMcpServerUiState,
    callbacks: StdioFormCallbacks,
) {
    TetherTextField(
        value = state.name,
        onValueChange = callbacks.onNameChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.mcp_add_name_label)) },
        supportingText = { Text(stringResource(R.string.mcp_add_name_rule)) },
        isError = state.name.isNotEmpty() && !state.nameValid,
        enabled = state.addedId == null && !state.adding,
        singleLine = true,
        textStyle = TetherTheme.mono,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None),
    )
    TetherTextField(
        value = state.command,
        onValueChange = callbacks.onCommandChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.mcp_stdio_command_label)) },
        supportingText = { Text(stringResource(R.string.mcp_stdio_command_rule)) },
        isError = state.command.isNotEmpty() && !state.commandValid,
        enabled = state.addedId == null && !state.adding,
        singleLine = true,
        textStyle = TetherTheme.mono,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii),
    )
    TetherTextField(
        value = state.arguments,
        onValueChange = callbacks.onArgumentsChange,
        modifier = Modifier.fillMaxWidth(),
        label = { Text(stringResource(R.string.mcp_stdio_arguments_label)) },
        supportingText = { Text(stringResource(R.string.mcp_stdio_arguments_rule)) },
        isError = state.arguments.isNotEmpty() && !state.argumentsValid,
        enabled = state.addedId == null && !state.adding,
        minLines = 2,
        textStyle = TetherTheme.mono,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None),
    )
}

@Composable
private fun EnvironmentFields(
    state: AddStdioMcpServerUiState,
    callbacks: StdioFormCallbacks,
) {
    Text(
        text = stringResource(R.string.mcp_stdio_environment_title),
        style = MaterialTheme.typography.labelLarge,
        color = TetherTheme.colors.text,
        modifier = Modifier.semantics { heading() },
    )
    Text(
        text = stringResource(R.string.mcp_stdio_environment_rule),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    state.environment.forEachIndexed { index, draft ->
        EnvironmentRow(index, draft, state, callbacks)
    }
    if (state.addedId == null && state.canAddEnvironment) {
        SecondaryButton(
            label = stringResource(R.string.mcp_stdio_environment_add),
            onClick = callbacks.onAddEnvironment,
            icon = TetherIcons.Plus,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun EnvironmentRow(
    index: Int,
    draft: StdioEnvironmentDraft,
    state: AddStdioMcpServerUiState,
    callbacks: StdioFormCallbacks,
) {
    val editable = state.addedId == null && !state.adding
    Column(verticalArrangement = Arrangement.spacedBy(TetherSpace.space2)) {
        TetherTextField(
            value = draft.name,
            onValueChange = { callbacks.onEnvironmentNameChange(index, it) },
            modifier = Modifier.fillMaxWidth(),
            label = { Text(stringResource(R.string.mcp_stdio_environment_name_label)) },
            isError = draft.name.isNotEmpty() && !isValidEnvironmentName(draft.name),
            enabled = editable,
            singleLine = true,
            textStyle = TetherTheme.mono,
        )
        SecretField(
            value = draft.value,
            onValueChange = { callbacks.onEnvironmentValueChange(index, it) },
            label = stringResource(R.string.mcp_stdio_environment_value_label),
            revealed = draft.revealed,
            onToggleReveal = if (editable) ({ callbacks.onToggleReveal(index) }) else null,
            revealLabel = stringResource(R.string.mcp_add_reveal),
            hideLabel = stringResource(R.string.mcp_add_hide),
            pasteLabel = stringResource(R.string.mcp_add_paste),
            hint =
                if (draft.value.isEmpty() && draft.name in state.savedEnvironmentNames) {
                    stringResource(R.string.mcp_edit_keep_hint)
                } else {
                    null
                },
            enabled = editable,
        )
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            TetherIconButton(
                icon = TetherIcons.X,
                contentDescription = stringResource(R.string.mcp_stdio_environment_remove),
                onClick = { callbacks.onRemoveEnvironment(index) },
                enabled = editable,
            )
        }
    }
}
