package app.tether.session

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.appearance.LocalToolDetails
import app.tether.artifacts.LocalArtifactOpener
import app.tether.core.generated.MessageView
import app.tether.core.generated.ProviderView
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.tokens.TetherSpace
import app.tether.git.rememberReducedMotion
import app.tether.messages.AppMessages
import app.tether.session.agent.AgentApprovalSlot
import app.tether.session.agent.AgentScreenUi
import app.tether.session.agent.AgentTopBlock
import app.tether.session.agent.ExpandedCards
import app.tether.session.agent.ToolCardState
import app.tether.session.agent.expandedCardsSaver
import app.tether.session.agent.isToolResultOnly
import app.tether.session.agent.liveSection
import app.tether.session.agent.savedPreviewPaths
import app.tether.session.agent.settledCalls
import app.tether.session.agent.toolCallsFromMessages
import app.tether.session.servers.ServerBar
import app.tether.session.servers.ServerPreviewTarget
import app.tether.session.servers.ServerState
import app.tether.session.tools.artifactToAutoOpen
import kotlinx.coroutines.launch

/** Lazy items use persisted IDs so rows keep their identity as text arrives. */
@Composable
fun TranscriptContent(
    messages: List<MessageView>,
    failed: Boolean,
    title: String,
    subtitle: String? = null,
    status: SessionStatus? = null,
    modelName: String? = null,
    usage: SessionUsage? = null,
    turn: TurnState = TurnState(),
    provider: ProviderView? = null,
    offline: Boolean = false,
    onBack: () -> Unit,
    onModelClick: (() -> Unit)? = null,
    onModeClick: (() -> Unit)? = null,
    onMore: (() -> Unit)? = null,
    onOpenDrawer: (() -> Unit)? = null,
    onReviewChanges: (() -> Unit)? = null,
    onOpenCost: (() -> Unit)? = null,
    onRetry: (() -> Unit)? = null,
    onOpenProviders: (() -> Unit)? = null,
    onDismissStopped: () -> Unit = {},
    onLongPress: ((MessageView) -> Unit)? = null,
    onEditMessage: ((MessageView) -> Unit)? = null,
    onRegenerate: (() -> Unit)? = null,
    toasts: AppMessages? = null,
    onPreviewFile: ((String) -> Unit)? = null,
    onOpenFinding: ((String, Int) -> Unit)? = null,
    onPreviewHtml: ((String) -> Unit)? = null,
    composer: (@Composable () -> Unit)? = null,
    agent: AgentScreenUi? = null,
    onSendPlanEdit: ((String) -> Unit)? = null,
    onOpenBudgets: () -> Unit = {},
    servers: ServerState = ServerState(),
    serverPreview: ServerPreviewTarget? = null,
    onPreviewServer: (ServerPreviewTarget) -> Unit = {},
    onStopServer: (String) -> Unit = {},
    emptyState: (@Composable () -> Unit)? = null,
) {
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val reducedMotion = rememberReducedMotion()
    val visible = remember(messages) { messages.filterNot { it.isToolResultOnly() } }
    val liveCalls = agent?.state?.calls.orEmpty()
    val saved = remember(messages) { toolCallsFromMessages(messages) }
    val turnOpen = turn.running || agent?.approvalsWaiting == true
    val settled = remember(liveCalls, saved, turnOpen) { settledCalls(liveCalls, saved, turnOpen) }
    val details = LocalToolDetails.current
    val live = agent?.liveSection(settled.keys, details).orEmpty()
    val footerRows = if (turn.hasFooter) 1 else 0
    val jump =
        followTail(listState, visible, footerRows + live.size, liveKey = agent?.state?.calls)
    val expanded = rememberSaveable(saver = expandedCardsSaver) { ExpandedCards() }
    val liveIds = liveCalls.map { it.id }.filterNot { it in settled }.toSet()
    val persisted =
        remember(saved, liveIds, settled) { saved.filterKeys { id -> id !in liveIds } + settled }
    val previewPaths = remember(messages, liveIds) { savedPreviewPaths(messages) }
    val tools =
        ToolCardState(
            persisted = persisted,
            expanded = expanded.ids,
            onToggle = expanded::toggle,
            onPreview = onPreviewFile,
            previewPaths = previewPaths,
            ciProgress = agent?.state?.ciProgress,
            fullOutputStates = agent?.fullOutputStates.orEmpty(),
            onLoadFullOutput = agent?.loop?.fullOutput?.let { loader -> loader::load },
            details = details,
        )
    val opener = LocalArtifactOpener.current
    var artifactOpened by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(liveCalls) {
        val id = artifactToAutoOpen(persisted.values, liveCalls, artifactOpened)
        if (id != null) {
            artifactOpened = true
            opener(id)
        }
    }
    LaunchedEffect(agent, messages) { agent?.loop?.onTranscript(messages) }
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            SessionTopBar(
                title = title,
                subtitle = subtitle,
                onBack = onBack,
                onOpenDrawer = onOpenDrawer,
                onReviewChanges = onReviewChanges,
                onMore = onMore,
            )
        },
    ) { padding ->
        Column(modifier = Modifier.fillMaxSize().padding(padding)) {
            agent?.let { AgentTopBlock(ui = it, onOpenBudgets = onOpenBudgets) }
            Box(modifier = Modifier.weight(1f)) {
                TranscriptList(
                    messages = visible,
                    failed = failed,
                    turn = turn,
                    provider = provider,
                    listState = listState,
                    onRetry = onRetry,
                    onOpenProviders = onOpenProviders,
                    onDismissStopped = onDismissStopped,
                    onLongPress = onLongPress,
                    agent = agent,
                    settled = settled.keys,
                    tools = tools,
                    onSendPlanEdit = onSendPlanEdit ?: {},
                    onEditMessage = onEditMessage,
                    onRegenerate = onRegenerate,
                    toasts = toasts,
                    onPreviewHtml = onPreviewHtml,
                    onOpenFinding = onOpenFinding,
                    emptyState = emptyState,
                )
                JumpToLatest(
                    pill = jump,
                    onClick = { scope.launch { scrollToLatest(listState, reducedMotion) } },
                    modifier =
                        Modifier
                            .align(Alignment.BottomEnd)
                            .padding(
                                horizontal = TetherSpace.space4,
                                vertical = TetherSpace.space3,
                            ),
                )
            }
            turn.proposedTool?.let { (tool, target) -> ProposedToolBar(tool, target) }
            StatusLine(status, usage, modelName, onModelClick, onModeClick, onOpenCost)
            if (offline) {
                InlineBanner(
                    text = stringResource(R.string.states_offline),
                    tone = BannerTone.Warning,
                    modifier = Modifier.padding(horizontal = TetherSpace.space4),
                )
            }
            agent?.let {
                AgentApprovalSlot(
                    ui = it,
                    modifier = Modifier.padding(top = TetherSpace.space2),
                )
            }
            ServerBar(
                state = servers,
                preview = serverPreview,
                onPreview = onPreviewServer,
                onStop = onStopServer,
                modifier = Modifier.padding(horizontal = TetherSpace.space3),
            )
            composer?.invoke()
        }
    }
}

/**
 * What an empty transcript shows: [emptyState] when the session has one (a new session shows what
 * it loads), otherwise the empty or failed line.
 */
@Composable
internal fun EmptyTranscript(
    failed: Boolean,
    emptyState: (@Composable () -> Unit)?,
) {
    if (!failed && emptyState != null) {
        emptyState()
        return
    }
    val label = if (failed) R.string.transcript_load_failed else R.string.transcript_empty
    Text(
        text = stringResource(label),
        color = TetherTheme.colors.text2,
        modifier = Modifier.padding(TetherSpace.space4),
    )
}
