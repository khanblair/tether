package app.tether.nav

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.di.AppModule
import app.tether.session.FirstMessage
import app.tether.session.StartChoice
import app.tether.session.StartResult
import app.tether.session.compose.CommandScreen
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The project and the session a slash command runs for. Either can be missing. */
internal data class CommandScope(
    val projectId: String?,
    val sessionId: String?,
)

/**
 * Opens the screen a slash command names, for [scope]. A screen the app does not have yet calls
 * [missing] instead.
 */
internal fun openCommandScreen(
    nav: TetherNav,
    scope: CommandScope,
    target: CommandScreen,
    arguments: String,
    missing: () -> Unit,
) {
    val projectId = scope.projectId
    val sessionId = scope.sessionId
    val path =
        when (target) {
            CommandScreen.Diff -> projectId?.let { gitDiffPath(it, null, false) }
            CommandScreen.CiRuns -> SETTINGS_CI_RUNS_ROUTE
            CommandScreen.Cost -> Route.Cost.path
            CommandScreen.Skills -> SKILLS_ROUTE
            CommandScreen.Memory -> MEMORY_ROUTE
            CommandScreen.Vault -> if (arguments == "lint") VAULT_LINT_ROUTE else VAULT_ROUTE
            CommandScreen.Linux -> linuxPath(projectId)
            CommandScreen.Doctor -> readinessPath(projectId)
            CommandScreen.Context -> sessionId?.let(::contextPath)
            CommandScreen.Help -> HELP_ROUTE
        }
    if (path == null) missing() else nav.open(path)
}

/** The messages a session start shows when it cannot finish. */
internal class StartMessages(
    val noKey: String,
    val addKey: String,
    val noModels: String,
    val openProviders: String,
    val failed: String,
)

/** What a start that did not open a session tells the person, and the action it offers. */
internal data class StartNotice(
    val text: String,
    val actionLabel: String?,
)

/** The notice for [result], or null when the session started. No key or model offers Providers. */
internal fun StartMessages.noticeFor(result: StartResult): StartNotice? =
    when (result) {
        is StartResult.Started -> null
        StartResult.NoKey -> StartNotice(noKey, addKey)
        StartResult.NoModels -> StartNotice(noModels, openProviders)
        StartResult.Failed -> StartNotice(failed, null)
    }

/** The start messages from the string resources. */
@Composable
internal fun rememberStartMessages(): StartMessages {
    val noKey = stringResource(R.string.project_home_no_key)
    val addKey = stringResource(R.string.project_home_add_key)
    val noModels = stringResource(R.string.project_home_no_models)
    val openProviders = stringResource(R.string.project_home_open_providers)
    val failed = stringResource(R.string.project_home_start_failed)
    return remember(noKey, addKey, noModels, openProviders, failed) {
        StartMessages(noKey, addKey, noModels, openProviders, failed)
    }
}

/**
 * Starts a session in the project with [projectId] and opens the real session screen. A start
 * that cannot finish shows the message that fits it, with a way to Providers when a key or a
 * model is missing, and stays where it is. A [draft] is held for the new session's screen, which
 * sends it once; [onNotStarted] runs when no session started, so the caller can give the draft
 * back to the person.
 */
internal fun startNewSession(
    module: AppModule,
    nav: TetherNav,
    projectId: String?,
    scope: CoroutineScope,
    messages: StartMessages,
    draft: FirstMessage? = null,
    onNotStarted: () -> Unit = {},
    choice: StartChoice = StartChoice(),
) {
    if (projectId == null) {
        module.messages.show(messages.failed)
        onNotStarted()
        return
    }
    val request =
        StartRequest(draft, onNotStarted) { module.sessionStarter.start(projectId, choice) }
    launchStart(module, nav, scope, messages, request)
}

/**
 * Starts a chat, a session with no project, and opens it. The first message works as in
 * [startNewSession].
 */
internal fun startNewChat(
    module: AppModule,
    nav: TetherNav,
    scope: CoroutineScope,
    messages: StartMessages,
    draft: FirstMessage? = null,
    onNotStarted: () -> Unit = {},
    choice: StartChoice = StartChoice(),
) {
    val request = StartRequest(draft, onNotStarted) { module.sessionStarter.startChat(choice) }
    launchStart(module, nav, scope, messages, request)
}

/** One start: the first message, what to do when no session started, and how to start. */
private class StartRequest(
    val draft: FirstMessage?,
    val onNotStarted: () -> Unit,
    val start: () -> StartResult,
)

private fun launchStart(
    module: AppModule,
    nav: TetherNav,
    scope: CoroutineScope,
    messages: StartMessages,
    request: StartRequest,
) {
    scope.launch {
        val result = startSafely(request.start)
        val notice = messages.noticeFor(result)
        if (result is StartResult.Started) {
            request.draft?.let { module.startDrafts.put(result.sessionId, it) }
            nav.open("session/${Uri.encode(result.sessionId)}")
        } else if (notice != null) {
            request.onNotStarted()
            module.messages.show(
                text = notice.text,
                actionLabel = notice.actionLabel,
                onAction = notice.actionLabel?.let { { nav.go(Route.Providers) } },
            )
        }
    }
}

@Suppress("TooGenericExceptionCaught")
private suspend fun startSafely(start: () -> StartResult): StartResult =
    withContext(Dispatchers.IO) {
        try {
            start()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            StartResult.Failed
        }
    }
