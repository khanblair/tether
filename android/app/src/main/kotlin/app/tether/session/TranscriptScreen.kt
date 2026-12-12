package app.tether.session

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.artifacts.TextArtifactGateway
import app.tether.core.generated.CoreEventView
import app.tether.core.generated.MessageView
import app.tether.core.generated.RoleView
import app.tether.design.components.PrimaryButton
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.greeting.Suggestion
import app.tether.messages.AppMessages
import app.tether.readiness.BatteryGuidanceOfferStore
import app.tether.readiness.offerBatteryGuidanceIfDue
import app.tether.readiness.runningForMs
import app.tether.review.ReviewGateway
import app.tether.session.agent.rememberAgentLoop
import app.tether.session.agent.rememberAgentScreen
import app.tether.session.compose.CommandScreen
import app.tether.session.compose.commandHooksOf
import app.tether.session.servers.ServerPreviewTarget
import app.tether.session.servers.ServerStateHolder
import app.tether.session.servers.serverPreviewAction
import app.tether.session.servers.serverStopAction

/**
 * Persisted messages are read off the main thread when the session route opens. A new
 * [suggestion] puts its text in the composer, so a screen can fill it without losing photos.
 */
@Composable
fun TranscriptScreen(
    connection: SessionConnection?,
    onBack: () -> Unit,
    sheets: SessionSheetEnv? = null,
    onOpenBudgets: (() -> Unit)? = null,
    onOpenBattery: (() -> Unit)? = null,
    emptyState: (@Composable () -> Unit)? = null,
    suggestion: Suggestion = Suggestion(""),
    initialDraft: String? = null,
    startDraft: FirstMessage? = null,
    initialImage: String? = null,
    artifactGateway: TextArtifactGateway? = null,
    onOpenArtifact: ((String) -> Unit)? = null,
    reviewGateway: ReviewGateway? = null,
    onOpenFinding: ((String, Int) -> Unit)? = null,
) {
    var snapshot by remember(connection) { mutableStateOf<TranscriptSnapshot?>(null) }
    var failed by remember(connection) { mutableStateOf(false) }
    var turn by remember(connection) { mutableStateOf(TurnState()) }
    var actionsFor by remember(connection) { mutableStateOf<MessageView?>(null) }
    var proposalFor by remember(connection) { mutableStateOf<MessageView?>(null) }
    val sheetControl = remember(connection) { SessionSheetControl() }
    BypassReturnPrompt(snapshot, sheetControl, enabled = sheets != null)
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val batteryOfferStore = remember { BatteryGuidanceOfferStore(context) }
    var turnStartedAt by remember(connection) { mutableLongStateOf(0L) }
    var showBatteryOffer by remember(connection) { mutableStateOf(false) }
    val offline = rememberOffline()
    val messages = snapshot?.messages.orEmpty()
    val agent = rememberAgentLoop(connection)
    val agentUi = rememberAgentScreen(agent)
    // A chat has no project: its hidden workspace id is never read as a project.
    val isChat = connection?.isChat == true
    val project =
        rememberProjectSummary(sheets?.projects, connection?.projectId.takeUnless { isChat })
    val serverState = remember(connection) { ServerStateHolder() }
    val servers by serverState.state.collectAsStateWithLifecycle()
    var serverPreview by remember(connection) { mutableStateOf<ServerPreviewTarget?>(null) }
    val stopFailed = stringResource(R.string.server_stop_failed)
    val previewReady = stringResource(R.string.server_preview_ready)
    val openLabel = stringResource(R.string.server_open)
    val stoppedFormat = stringResource(R.string.server_stopped_code)
    val openServerPreview = serverPreviewAction(sheets)
    val stopServer =
        serverStopAction(scope, connection) { sheets?.messages?.show(stopFailed) }
    val linkOpener = rememberServerLinkOpener(servers, openServerPreview)
    val onSnapshotLoaded: (TranscriptSnapshot) -> Unit = {
        serverState.loadOnce(it.processes)
        snapshot = it
    }

    /** A turn starts: the last turn's cards clear, and the send shows as running. */
    fun startTurn() {
        val now = android.os.SystemClock.elapsedRealtime()
        turnStartedAt = now
        agent?.onNewTurn()
        // The last turn's preview line is old once a new turn starts.
        serverPreview = null
        turn = turn.onSendStarted()
        offerBatteryGuidanceIfDue(
            store = batteryOfferStore,
            turnStarting = true,
            runningForMs = 0L,
        ) { showBatteryOffer = true }
    }

    fun retryLast() {
        val active = connection ?: return
        if (agentUi?.approvalsWaiting == true) return
        scope.resendLastMessage(
            active,
            messages,
            onStart = { startTurn() },
            onFailed = { turn = turn.onSendFailed() },
        )
    }

    /** Sends the plan back as a message. The plan card closes first. */
    fun sendPlanEdit(
        active: SessionConnection,
        text: String,
    ) {
        if (agentUi?.approvalsWaiting == true) return
        agent?.onPlanSent()
        scope.sendTurn(active, text, onStart = { startTurn() }, onFailed = {
            turn =
                turn.onSendFailed()
        })
    }
    val chat =
        rememberChatActions(
            connection = connection,
            messages = messages,
            busy = sessionBusy(turn, agentUi),
            onStart = { startTurn() },
            onFailed = { turn = turn.onSendFailed() },
        )
    LaunchedEffect(agent) { agent?.hydrate() }
    StartDraftEffect(
        draft = startDraft,
        connection = connection,
        transcriptLoaded = snapshot != null,
        transcriptEmpty = messages.isEmpty(),
        send = { active, message ->
            scope.sendFirstMessage(
                context = context,
                connection = active,
                message = message,
                messages = sheets?.messages,
                hooks =
                    SendHooks(
                        onStart = { startTurn() },
                        onFailed = { turn = turn.onSendFailed() },
                    ),
            )
        },
    )
    SnapshotReload(
        connection = connection,
        reloads = sheetControl.reloads,
        onLoaded = onSnapshotLoaded,
        onFailed = { failed = true },
    )
    CoreEvents(
        connection = connection,
        onEvent = { event ->
            agent?.onEvent(event)
            turn = turn.onEvent(event, System.currentTimeMillis())
            offerBatteryGuidanceIfDue(
                store = batteryOfferStore,
                turnStarting = false,
                runningForMs =
                    runningForMs(
                        turn.running,
                        turnStartedAt,
                        android.os.SystemClock.elapsedRealtime(),
                    ),
            ) { showBatteryOffer = true }
            handleServerEvent(event, serverState, sheets, stoppedFormat) { target ->
                serverPreview = target
                sheets?.messages?.show(previewReady, openLabel) { openServerPreview(target) }
            }
        },
        onLoaded = onSnapshotLoaded,
        onFailed = { failed = true },
    )
    CompositionLocalProvider(LocalLinkOpener provides linkOpener) {
        TranscriptContent(
            messages = messages,
            failed = failed,
            title = topBarTitle(snapshot?.details?.title),
            subtitle = transcriptSubtitle(isChat, project),
            status = snapshot?.let { it.status.shownWith(it.bypass) },
            modelName = snapshot?.modelName,
            usage = snapshot?.usage,
            turn = turn,
            provider = snapshot?.details?.provider,
            offline = offline,
            onBack = onBack,
            onOpenDrawer = sheets?.openDrawer,
            onReviewChanges = reviewOpener(sheets, isChat),
            onOpenCost = screenOpener(sheets, CommandScreen.Cost),
            onModelClick = sheetOpener(sheets, sheetControl, SessionSheetKind.Model),
            onModeClick = sheetOpener(sheets, sheetControl, SessionSheetKind.Mode),
            onMore = sheetOpener(sheets, sheetControl, SessionSheetKind.Menu),
            onRetry = retryAction(connection, messages, ::retryLast),
            onOpenProviders = sheets?.openProviders,
            onDismissStopped = { turn = turn.onDismissStopped() },
            onLongPress = { actionsFor = it },
            onEditMessage = chat.onEditMessage,
            onRegenerate = chat.onRegenerate,
            toasts = sheets?.messages,
            onPreviewFile = sheets?.openPreview,
            onPreviewHtml = sheets?.openInlinePreview,
            agent = agentUi,
            onSendPlanEdit =
                connection?.let { active ->
                    { text: String -> sendPlanEdit(active, text) }
                },
            onOpenBudgets = onOpenBudgets ?: {},
            emptyState = emptyState.takeIf { snapshot != null },
            servers = servers,
            serverPreview = serverPreview,
            onPreviewServer = { target ->
                // Opened, so the line has done its job.
                if (serverPreview == target) serverPreview = null
                openServerPreview(target)
            },
            onStopServer = stopServer,
            composer =
                connection?.let { active ->
                    {
                        ComposerControls(
                            connection = active,
                            running = turn.running,
                            onSendStart = { startTurn() },
                            onSendFailed = { turn = turn.onSendFailed() },
                            sendBlocked = agentUi?.approvalsWaiting == true,
                            files = sheets?.files,
                            messages = sheets?.messages,
                            commands =
                                sheets?.let {
                                    commandHooksOf(
                                        it,
                                        sheetControl,
                                        review = reviewGateway,
                                        reviewStarted = { turn = turn.onSendStarted() },
                                        reviewFinished = { turn = turn.copy(running = false) },
                                    )
                                },
                            supportsImages = snapshot?.supportsImages == true,
                            webSearchSupported = snapshot?.details?.webSearchSupported == true,
                            webSearch = snapshot?.details?.webSearch == true,
                            initialDraft = initialDraft,
                            initialImage = initialImage,
                            suggestion = suggestion,
                        )
                    }
                },
            onOpenFinding = onOpenFinding,
        )
    }
    MessageSheetSlot(
        message = actionsFor,
        toasts = sheets?.messages,
        onDone = { actionsFor = null },
        onSaveArtifact =
            artifactSaveAction(artifactGateway, connection) { chosen ->
                actionsFor = null
                proposalFor = chosen
            },
    )
    ArtifactProposalSlot(
        proposal = proposalFor,
        gateway = artifactGateway,
        connection = connection,
        onDone = { proposalFor = null },
        onOpenArtifact = onOpenArtifact,
    )
    ChatEditSlot(chat)
    SessionSheetsSlot(
        connection = connection,
        sheets = sheets,
        control = sheetControl,
        isRunning = { turn.running },
        mode = composerMode(snapshot),
        modelLabel = snapshot?.modelName.orEmpty(),
        isChat = isChat,
    )
    if (showBatteryOffer) {
        AlertDialog(
            onDismissRequest = { showBatteryOffer = false },
            title = { Text(stringResource(R.string.battery_offer_title)) },
            text = { Text(stringResource(R.string.battery_offer_body)) },
            confirmButton = {
                PrimaryButton(
                    label = stringResource(R.string.battery_offer_open),
                    onClick = {
                        showBatteryOffer = false
                        onOpenBattery?.invoke()
                    },
                )
            },
            dismissButton = {
                TetherTextButton(
                    label = stringResource(R.string.battery_offer_later),
                    onClick = { showBatteryOffer = false },
                    tone = TextButtonTone.Neutral,
                )
            },
        )
    }
}

/** Retry shows only when a session is open and a user message is there to send again. */
private fun retryAction(
    connection: SessionConnection?,
    messages: List<MessageView>,
    retry: () -> Unit,
): (() -> Unit)? = if (connection != null && lastUserText(messages) != null) retry else null

/** Save as artifact is offered only when a session is open and an artifact store exists. */
private fun artifactSaveAction(
    artifactGateway: TextArtifactGateway?,
    connection: SessionConnection?,
    onChosen: (MessageView) -> Unit,
): ((MessageView) -> Unit)? = if (artifactGateway != null && connection != null) onChosen else null

/** The sheet that proposes an artifact from the chosen message. Hidden while [proposal] is null. */
@Composable
private fun ArtifactProposalSlot(
    proposal: MessageView?,
    gateway: TextArtifactGateway?,
    connection: SessionConnection?,
    onDone: () -> Unit,
    onOpenArtifact: ((String) -> Unit)?,
) {
    if (proposal == null || gateway == null || connection == null) return
    SessionArtifactProposalSheet(
        gateway = gateway,
        text = plainText(proposal),
        sourceProjectId = connection.projectId.takeUnless { connection.isChat },
        sourceSessionId = connection.sessionId,
        onDismiss = onDone,
        onSaved = { id ->
            onDone()
            onOpenArtifact?.invoke(id)
        },
    )
}

/** The top bar title: the session's title, or the route title while the snapshot is loading. */
@Composable
private fun topBarTitle(title: String?): String =
    if (title == null) stringResource(R.string.route_session_title) else sessionTitleText(title)

/** The sheet for the message a long press chose. It is hidden while [message] is null. */
@Composable
private fun MessageSheetSlot(
    message: MessageView?,
    toasts: AppMessages?,
    onDone: () -> Unit,
    onSaveArtifact: ((MessageView) -> Unit)?,
) {
    val copy = rememberCopyMessage(toasts)
    message?.let { chosen ->
        MessageActionsSheet(
            onCopy = {
                copy(chosen)
                onDone()
            },
            onDismiss = onDone,
            onSaveArtifact =
                if (chosen.role == RoleView.ASSISTANT &&
                    plainText(chosen).isNotBlank()
                ) {
                    onSaveArtifact?.let { save -> { save(chosen) } }
                } else {
                    null
                },
        )
    }
}

/** Events that end a turn, including a stopped one. Each one clears the running state. */
internal fun CoreEventView.endsTurn(): Boolean =
    when (this) {
        is CoreEventView.TurnFinished,
        is CoreEventView.TurnFailed,
        is CoreEventView.TurnInterrupted,
        -> true
        else -> false
    }
