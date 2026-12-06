package app.tether.settings.connectors

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.providers.firstText
import app.tether.settings.SettingsPage
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val TICK_MS = 1_000L
private const val IDLE_TICK_MS = 60_000L
private const val SKELETON_ROWS = 3
private const val SKELETON_LABEL_WIDTH = 0.6f

/**
 * A chat connector screen: setup steps, the bot token, pairing, linked chats, the service switch,
 * and removing the bot. [kind] picks the words. [viewModel] holds the state and runs the calls.
 */
@Composable
fun ConnectorScreen(
    kind: ChatConnectorKind,
    viewModel: ConnectorViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboard.current
    val pairingOpen = state.pairing != null
    LaunchedEffect(pairingOpen) {
        while (true) {
            viewModel.tick()
            delay(if (pairingOpen) TICK_MS else IDLE_TICK_MS)
        }
    }
    val handlers =
        ConnectorHandlers(
            onTokenChange = viewModel::editToken,
            onPaste = { scope.launch { clipboard.firstText()?.let(viewModel::editToken) } },
            onSave = viewModel::saveToken,
            onPair = viewModel::startPairing,
            onUnpair = viewModel::unpair,
            onToggleService = viewModel::toggleService,
            onRemove = viewModel::requestClear,
            onConfirmRemove = viewModel::confirmClear,
            onDismissRemove = viewModel::dismissClear,
            onRetry = viewModel::refresh,
        )
    SettingsPage(title = stringResource(kind.strings().title), onBack = onBack) {
        ConnectorBody(kind = kind, state = state, handlers = handlers)
    }
}

/** The callbacks of a chat connector screen. The screen passes the ViewModel's functions in. */
@Suppress("LongParameterList")
data class ConnectorHandlers(
    val onTokenChange: (String) -> Unit,
    val onPaste: () -> Unit,
    val onSave: () -> Unit,
    val onPair: () -> Unit,
    val onUnpair: (String) -> Unit,
    val onToggleService: () -> Unit,
    val onRemove: () -> Unit,
    val onConfirmRemove: () -> Unit,
    val onDismissRemove: () -> Unit,
    val onRetry: () -> Unit,
)

/** The body of the screen for each state: a skeleton, the read failure, or the content. */
@Composable
internal fun ConnectorBody(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    handlers: ConnectorHandlers,
) {
    when (val screen = state.screen) {
        ConnectorScreenState.Loading -> ConnectorSkeleton(kind)
        is ConnectorScreenState.Failed ->
            InlineBanner(
                text = stringResource(screen.failure.messageRes(kind)),
                tone = BannerTone.Danger,
                actionLabel = stringResource(R.string.connectors_retry),
                onAction = handlers.onRetry,
            )
        is ConnectorScreenState.Content -> ConnectorContent(kind, state, screen.status, handlers)
    }
}

/** The loaded screen: the failure of the last action, then each section in order. */
@Composable
private fun ConnectorContent(
    kind: ChatConnectorKind,
    state: ConnectorUiState,
    status: ConnectorStatus,
    handlers: ConnectorHandlers,
) {
    val failure = state.failure?.takeUnless { state.confirmingClear }
    if (failure != null) {
        InlineBanner(text = stringResource(failure.messageRes(kind)), tone = BannerTone.Danger)
    }
    SetupSteps(kind)
    TokenSection(kind, state, status, handlers)
    PairSection(kind, state, status, handlers)
    ChatsSection(status.linkedChats, state.nowMs, state.busy, handlers.onUnpair)
    ServiceSection(kind, status, state.nowMs, state.busy, handlers.onToggleService)
    Text(
        text = stringResource(R.string.connectors_service_plain),
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
    if (status.configured) {
        RemoveBotAction(busy = state.busy, onRemove = handlers.onRemove)
    }
    if (state.confirmingClear) {
        RemoveBotSheet(kind, state, handlers)
    }
}

/** The loading state: grey bars in place of the sections, with one spoken label. */
@Composable
internal fun ConnectorSkeleton(kind: ChatConnectorKind) {
    val label = stringResource(kind.strings().loading)
    ListGroup(modifier = Modifier.semantics { contentDescription = label }) {
        repeat(SKELETON_ROWS) { index ->
            if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
            Column(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .height(TetherSize.touchMin)
                        .padding(horizontal = TetherSpace.space4),
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    modifier =
                        Modifier
                            .fillMaxWidth(SKELETON_LABEL_WIDTH)
                            .height(TetherSpace.space3)
                            .clip(RoundedCornerShape(TetherRadius.sm))
                            .background(TetherTheme.colors.surfaceSunken),
                )
            }
        }
    }
}
