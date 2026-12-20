package app.tether.settings.mcp

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.DangerButton
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.components.SecondaryButton
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherBorder
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage

/**
 * One server and its tools. [onRemoved] runs once the server is gone, so the host can leave this
 * screen. [onEdit] opens the edit form for the server. Every other action goes to the view model.
 */
@Composable
fun McpServerDetailScreen(
    viewModel: McpServerDetailViewModel,
    signIn: McpSignInViewModel,
    onBack: () -> Unit,
    onRemoved: () -> Unit,
    onEdit: (McpServer) -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val signInState by signIn.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.removed) {
        if (state.removed) onRemoved()
    }
    McpSignInEffects(signIn = signIn, viewModel = viewModel)
    McpServerDetailContent(
        state = state,
        onBack = onBack,
        onEdit = onEdit,
        onToggleTool = viewModel::setToolEnabled,
        onApproval = viewModel::setToolApproval,
        onTest = viewModel::test,
        onRefresh = viewModel::refreshTools,
        onConfirmCommand = viewModel::confirmCommand,
        onCancelCommand = viewModel::cancelCommand,
        onAskRemove = viewModel::askRemove,
        onConfirmRemove = viewModel::confirmRemove,
        onCancelRemove = viewModel::cancelRemove,
        onDismissProblem = viewModel::dismissProblem,
        signIn = signInState,
        signInHandlers = signInHandlers(signIn, state.server?.id),
    )
}

/**
 * Opens the login page that the sign-in asks for, and reloads the server when a sign-in finishes.
 * A link that no app can open cancels the sign-in, so it does not wait for a page.
 */
@Composable
private fun McpSignInEffects(
    signIn: McpSignInViewModel,
    viewModel: McpServerDetailViewModel,
) {
    val context = LocalContext.current
    LaunchedEffect(signIn) {
        signIn.openUrl.collect { url -> openSignInPage(context, url) { signIn.cancel() } }
    }
    LaunchedEffect(signIn, viewModel) {
        signIn.finished.collect { viewModel.reload() }
    }
}

/** Opens [url] in a browser. Outside an activity the browser needs a new task. */
private fun openSignInPage(
    context: Context,
    url: String,
    onNoApp: () -> Unit,
) {
    val intent = Intent(Intent.ACTION_VIEW, url.toUri())
    if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        context.startActivity(intent)
    } catch (ignored: ActivityNotFoundException) {
        onNoApp()
    }
}

/** The sign-in actions for the server on screen. They do nothing until the server has loaded. */
private fun signInHandlers(
    signIn: McpSignInViewModel,
    serverId: String?,
): McpSignInHandlers =
    McpSignInHandlers(
        onSignIn = { serverId?.let(signIn::start) },
        onCancel = signIn::cancel,
        onSignOut = { serverId?.let(signIn::signOut) },
        onDismissProblem = signIn::dismissProblem,
        onSubmitClientId = { clientId, secret ->
            serverId?.let { signIn.submitClientId(it, clientId, secret) }
        },
    )

/** The detail screen without a view model, so previews can show each state. */
@Composable
internal fun McpServerDetailContent(
    state: McpServerDetailUiState,
    onBack: () -> Unit,
    onEdit: (McpServer) -> Unit,
    onToggleTool: (String, Boolean) -> Unit,
    onApproval: (String, McpApproval) -> Unit,
    onTest: () -> Unit,
    onRefresh: () -> Unit,
    onConfirmCommand: () -> Unit,
    onCancelCommand: () -> Unit,
    onAskRemove: () -> Unit,
    onConfirmRemove: () -> Unit,
    onCancelRemove: () -> Unit,
    onDismissProblem: () -> Unit,
    signIn: McpSignInState = McpSignInState(),
    signInHandlers: McpSignInHandlers = McpSignInHandlers(),
) {
    val server = state.server
    SettingsPage(title = server?.name ?: stringResource(R.string.mcp_title), onBack = onBack) {
        when {
            state.loading -> Unit
            server == null -> state.loadProblem?.let { LoadProblemBanner(it) }
            else ->
                ServerBody(
                    server = server,
                    state = state,
                    onEdit = { onEdit(server) },
                    onToggleTool = onToggleTool,
                    onApproval = onApproval,
                    onTest = onTest,
                    onRefresh = onRefresh,
                    onAskRemove = onAskRemove,
                    onDismissProblem = onDismissProblem,
                    signIn = signIn,
                    signInHandlers = signInHandlers,
                )
        }
    }
    McpSignInSheet(signIn = signIn, handlers = signInHandlers)
    if (server != null && state.confirmingRemove) {
        RemoveServerSheet(
            name = server.name,
            busy = state.busy,
            onConfirm = onConfirmRemove,
            onCancel = onCancelRemove,
        )
    }
    CommandConfirmation(state = state, onConfirm = onConfirmCommand, onCancel = onCancelCommand)
}

/** The confirmation dialog for a command the server needs to run, when there is one. */
@Composable
private fun CommandConfirmation(
    state: McpServerDetailUiState,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    state.confirmationCommand?.let { command ->
        McpCommandConfirmationDialog(command = command, onConfirm = onConfirm, onCancel = onCancel)
    }
}

/** The address, the tools, the approval note, and the actions. */
@Composable
private fun ServerBody(
    server: McpServer,
    state: McpServerDetailUiState,
    onEdit: () -> Unit,
    onToggleTool: (String, Boolean) -> Unit,
    onApproval: (String, McpApproval) -> Unit,
    onTest: () -> Unit,
    onRefresh: () -> Unit,
    onAskRemove: () -> Unit,
    onDismissProblem: () -> Unit,
    signIn: McpSignInState,
    signInHandlers: McpSignInHandlers,
) {
    SectionTitle(text = stringResource(R.string.mcp_detail_address))
    Text(
        text =
            if (server.transport == McpTransport.Stdio) {
                stringResource(R.string.mcp_stdio_transport)
            } else {
                stringResource(R.string.mcp_http_transport)
            },
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    Text(
        text = server.displayCommand ?: server.url,
        style = TetherTheme.mono,
        color = TetherTheme.colors.text,
        modifier = Modifier.fillMaxWidth(),
    )
    McpSignInRow(
        server = server,
        state = signIn,
        onSignIn = signInHandlers.onSignIn,
        onCancel = signInHandlers.onCancel,
        onSignOut = signInHandlers.onSignOut,
        onDismissProblem = signInHandlers.onDismissProblem,
    )
    val keys = server.savedKeys()
    if (keys.isNotEmpty()) SavedKeys(keys)
    state.problem?.let { problem ->
        InlineBanner(
            text = stringResource(problem.messageRes()),
            tone = BannerTone.Danger,
            actionLabel = stringResource(R.string.mcp_dismiss),
            onAction = onDismissProblem,
        )
    }
    SectionTitle(text = stringResource(R.string.mcp_detail_tools_title))
    if (server.tools.isEmpty()) {
        Text(
            text = stringResource(R.string.mcp_detail_no_tools),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    } else {
        ListGroup {
            server.tools.forEachIndexed { index, tool ->
                if (index > 0) {
                    HorizontalDivider(
                        thickness = TetherBorder.hairline,
                        color = TetherTheme.colors.line,
                    )
                }
                McpToolRow(
                    tool = tool,
                    enabled = !state.busy,
                    onToggle = { onToggleTool(tool.name, it) },
                    onApproval = { onApproval(tool.name, it) },
                )
            }
        }
    }
    Text(
        text = stringResource(R.string.mcp_approval_note),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text3,
    )
    state.testResult?.let { result ->
        Text(
            text =
                when (result) {
                    is McpTestResult.Connected -> testPassedText(result.toolCount)
                    McpTestResult.Failed -> stringResource(R.string.mcp_test_failed)
                },
            color =
                when (result) {
                    is McpTestResult.Connected -> TetherTheme.colors.success
                    McpTestResult.Failed -> TetherTheme.colors.danger
                },
            style = MaterialTheme.typography.bodySmall,
        )
    }
    SecondaryButton(
        label = stringResource(R.string.mcp_edit_server),
        onClick = onEdit,
        enabled = !state.busy,
        modifier = Modifier.fillMaxWidth(),
    )
    SecondaryButton(
        label = stringResource(R.string.mcp_test),
        onClick = onTest,
        enabled = !state.busy,
        modifier = Modifier.fillMaxWidth(),
    )
    SecondaryButton(
        label = stringResource(R.string.mcp_refresh_tools),
        onClick = onRefresh,
        enabled = !state.busy,
        modifier = Modifier.fillMaxWidth(),
    )
    DangerButton(
        label = stringResource(R.string.mcp_remove_server),
        onClick = onAskRemove,
        enabled = !state.busy,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** The client ID sheet, shown while the login service waits for a client ID from the person. */
@Composable
private fun McpSignInSheet(
    signIn: McpSignInState,
    handlers: McpSignInHandlers,
) {
    if (signIn.phase != McpSignInPhase.NeedsClientId) return
    McpClientIdSheet(
        host = signIn.clientIdHost.orEmpty(),
        onSubmit = handlers.onSubmitClientId,
        onDismiss = handlers.onCancel,
    )
}

/** The names of the saved keys. Only names are shown, never a value. */
@Composable
private fun SavedKeys(keys: List<McpSavedKey>) {
    SectionTitle(text = stringResource(R.string.mcp_detail_saved_keys_title))
    Text(
        text = stringResource(R.string.mcp_detail_saved_keys_rule),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    keys.forEach { key ->
        Text(
            text = stringResource(key.kind.labelRes(), key.name),
            style = TetherTheme.mono,
            color = TetherTheme.colors.text,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@StringRes
private fun McpKeyKind.labelRes(): Int =
    when (this) {
        McpKeyKind.Header -> R.string.mcp_detail_key_header
        McpKeyKind.Environment -> R.string.mcp_detail_key_environment
        McpKeyKind.UrlSecret -> R.string.mcp_detail_key_url
    }

/** The banner for a server that is missing or could not be read. */
@Composable
private fun LoadProblemBanner(problem: McpProblem) {
    InlineBanner(text = stringResource(problem.messageRes()), tone = BannerTone.Danger)
}

/** The remove confirmation. It names the server, says what goes, and offers a way back. */
@Composable
private fun RemoveServerSheet(
    name: String,
    busy: Boolean,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.mcp_remove_title, name), onDismiss = onCancel) {
        Text(
            text = stringResource(R.string.mcp_remove_body),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
            modifier = Modifier.padding(horizontal = TetherSpace.space4),
        )
        Column(modifier = Modifier.padding(horizontal = TetherSpace.space4)) {
            DangerButton(
                label = stringResource(R.string.mcp_remove_confirm),
                onClick = onConfirm,
                enabled = !busy,
                filled = true,
                modifier = Modifier.fillMaxWidth(),
            )
            TetherTextButton(
                label = stringResource(R.string.mcp_remove_keep),
                onClick = onCancel,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
