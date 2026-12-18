package app.tether.nav

import android.util.Log
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.core.generated.SessionRuntimeException
import app.tether.di.AppModule
import app.tether.di.createReviewGateway
import app.tether.greeting.GreetingKind
import app.tether.greeting.StartGreeting
import app.tether.greeting.Suggestion
import app.tether.greeting.SuggestionSaver
import app.tether.platform.clearTurnNotice
import app.tether.session.FirstMessageSaver
import app.tether.session.SessionConnection
import app.tether.session.SessionSheetEnv
import app.tether.session.SessionUnavailableScreen
import app.tether.session.TranscriptScreen
import app.tether.session.restoreArchivedSession
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * A session's transcript. The connection opens off the main thread and lives with this back stack
 * entry, so it stays open while a screen such as a server preview is on top of the transcript.
 */
@Composable
internal fun SessionRoute(
    module: AppModule,
    nav: TetherNav,
    sessionId: String?,
    draft: String? = null,
    image: String? = null,
) {
    val onBack: () -> Unit = nav::back
    val scope = rememberCoroutineScope()
    // The finished-turn notice of this session has done its job once the session is on screen.
    val context = LocalContext.current
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        sessionId?.let { clearTurnNotice(context, it) }
    }
    val screenMissing = stringResource(R.string.compose_command_screen_missing)
    val startMessages = rememberStartMessages()
    val changeFailed = stringResource(R.string.session_error_settings)
    val holder: SessionConnectionHolder<SessionConnection> =
        viewModel(
            key = "session/$sessionId",
            factory =
                viewModelFactory {
                    initializer {
                        SessionConnectionHolder(
                            sessionId = sessionId,
                            release = { opened -> leaveSession(module, opened) },
                            launch = module::launchInBackground,
                            open = { id -> openSession(module, id) },
                        )
                    }
                },
        )
    val open by holder.state.collectAsStateWithLifecycle()
    // A message typed on Home. It is taken once and kept across a recreation, so it goes out once.
    val startDraft by rememberSaveable(sessionId, stateSaver = FirstMessageSaver) {
        mutableStateOf(sessionId?.let(module.startDrafts::take))
    }
    val connection = (open as? SessionOpen.Opened)?.connection
    // A chat's project id is its hidden workspace, so no project use gets it.
    val isChat = connection?.isChat == true
    val projectId = connection?.projectId.takeUnless { isChat }
    val reviewGateway = remember(module) { createReviewGateway(module) }
    var suggestion by rememberSaveable(stateSaver = SuggestionSaver) {
        mutableStateOf(Suggestion(""))
    }
    val unavailable = open as? SessionOpen.Unavailable
    if (unavailable != null) {
        SessionUnavailableScreen(onBack = onBack, reason = unavailable.reason)
    } else {
        TranscriptScreen(
            connection = connection,
            onBack = onBack,
            sheets =
                SessionSheetEnv(
                    providers = module.providerGateway,
                    messages = module.messages,
                    openProviders = { nav.go(Route.Providers) },
                    files = module.filesGateway,
                    openScreen = { target, arguments ->
                        openCommandScreen(
                            nav,
                            CommandScope(projectId, sessionId),
                            target,
                            arguments,
                        ) {
                            module.messages.show(screenMissing)
                        }
                    },
                    newSession = {
                        if (isChat) {
                            startNewChat(module, nav, scope, startMessages)
                        } else {
                            startNewSession(module, nav, projectId, scope, startMessages)
                        }
                    },
                    openDrawer = nav::openDrawer,
                    projects = module.home.projects,
                    leaveSession = onBack,
                    undoArchive = { id ->
                        module.launchInBackground {
                            restoreArchivedSession(module.sessionGateway, id)
                                .onSuccess { module.sessionChanges.notifySessionsChanged() }
                                .onFailure { module.messages.show(changeFailed) }
                        }
                    },
                    sessionsChanged = module.sessionChanges::notifySessionsChanged,
                    openPreview = nav.previewFile(projectId),
                    openInlinePreview = nav.previewInline(module.inlinePreviews),
                    reopenSession = {
                        sessionId?.let { id ->
                            nav.back()
                            nav.open("session/${android.net.Uri.encode(id)}")
                        }
                    },
                ),
            onOpenBudgets = { nav.open(SETTINGS_BUDGETS_ROUTE) },
            onOpenBattery = { nav.open(SETTINGS_BATTERY_ROUTE) },
            emptyState = {
                StartGreeting(
                    kind = if (isChat) GreetingKind.Chat else GreetingKind.Project,
                    onSuggestion = { text -> suggestion = suggestion.next(text) },
                )
            },
            suggestion = suggestion,
            initialDraft = draft,
            startDraft = startDraft,
            initialImage = image,
            artifactGateway = module.textArtifactGateway,
            onOpenArtifact = { id -> nav.open(artifactViewPath(id)) },
            reviewGateway = reviewGateway,
            onOpenFinding =
                projectId?.let { id -> { path, line -> nav.open(fileViewPath(id, path, line)) } },
        )
    }
}

/**
 * Opens the connection off the main thread. A [SessionRuntimeException] means the session cannot be
 * opened. Any other failure, such as a native panic, is logged by its class name and shown the same
 * way, so the app does not end. A cancellation is rethrown.
 */
private suspend fun openSession(
    module: AppModule,
    sessionId: String,
): SessionOpen<SessionConnection> =
    withContext(Dispatchers.IO) {
        try {
            SessionOpen.Opened(
                SessionConnection(
                    module.databasePath,
                    module.vault,
                    sessionId,
                    workspacesRoot = module.workspacesRoot,
                    platform = module.platform,
                ),
            )
        } catch (error: CancellationException) {
            throw error
        } catch (_: SessionRuntimeException) {
            SessionOpen.Unavailable(reason = null)
        } catch (
            @Suppress("TooGenericExceptionCaught") error: Exception,
        ) {
            val name = error.javaClass.simpleName
            Log.w(TAG, "session open failed: $name")
            SessionOpen.Unavailable(reason = name)
        }
    }

/**
 * Closes a session connection when its screen leaves the back stack. A session that was opened
 * and never got a message is deleted first, so starting a session nobody used leaves nothing in
 * the lists.
 */
private fun leaveSession(
    module: AppModule,
    opened: SessionConnection,
) {
    module.closeInBackground {
        closeDiscardingEmpty(
            isEmpty = { opened.transcript().isEmpty() },
            delete = {
                opened.settings.delete(opened.sessionId)
                module.sessionChanges.notifySessionsChanged()
            },
            close = opened::close,
            failed = { Log.w(TAG, "discard failed: ${it.javaClass.simpleName}") },
        )
    }
}

private const val TAG = "Tether"
