package app.tether.session.compose

import app.tether.review.ReviewCallException
import app.tether.review.ReviewGateway
import app.tether.review.ReviewProblem
import app.tether.session.SessionConnection
import app.tether.session.SessionMode
import app.tether.session.SessionSheetControl
import app.tether.session.SessionSheetEnv
import app.tether.session.SessionSheetKind
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What the session screen lets a slash command do. Each one runs on the main thread. */
class CommandHooks(
    val openSheet: (SessionSheetKind) -> Unit,
    val openScreen: (CommandScreen, String) -> Unit,
    val newSession: () -> Unit,
    val applied: () -> Unit,
    val review: ReviewGateway? = null,
    val reviewStarted: () -> Unit = {},
    val reviewFinished: () -> Unit = {},
)

/** The hooks a slash command uses, from the session's [env] and its open sheet [control]. */
fun commandHooksOf(
    env: SessionSheetEnv,
    control: SessionSheetControl,
    review: ReviewGateway? = null,
    reviewStarted: () -> Unit = {},
    reviewFinished: () -> Unit = {},
): CommandHooks =
    CommandHooks(
        openSheet = control::openSheet,
        openScreen = env.openScreen,
        newSession = env.newSession,
        applied = control::applied,
        review = review,
        reviewStarted = reviewStarted,
        reviewFinished = reviewFinished,
    )

/** What the composer lets a slash command show or send. */
interface CommandUi {
    /** Shows [text] in the snackbar. */
    fun notify(text: String)

    /** Sends [text] to the model as a turn. */
    fun sendPrompt(text: String)

    /** Asks the person where to save the Markdown export. */
    fun chooseExportFile()
}

/** Notices for commands that change the session or open a command screen. */
data class CommandNotices(
    val cleared: String,
    val planOn: String,
    val exported: String,
    val notAvailable: String,
)

/** Notices for commands that compact context or run user commands. */
data class CompactNotices(
    val compacting: String,
    val compacted: String,
    val runMissing: String,
    val failed: String,
)

/** The sentences shown while a review runs or fails. */
data class ReviewNotices(
    val reviewing: String,
    val noModel: String,
    val noChanges: String,
    val provider: String,
    val offline: String,
    val unavailable: String,
)

/** The sentences a command run can show, read from the string resources by the caller. */
class RunWords(
    val commands: CommandNotices,
    val compact: CompactNotices,
    val review: ReviewNotices,
)

/** Runs the effect of one slash command on [connection]. Core calls run on the IO dispatcher. */
class CommandRunner(
    private val connection: SessionConnection,
    private val hooks: CommandHooks,
    private val ui: CommandUi,
    private val words: RunWords,
) {
    /** Runs [effect]. A failed core call shows the failure notice and changes nothing else. */
    suspend fun run(effect: CommandEffect) {
        when (effect) {
            is CommandEffect.SendPrompt -> ui.sendPrompt(effect.text)
            CommandEffect.NewSession -> hooks.newSession()
            CommandEffect.ClearContext -> core(words.commands.cleared) { connection.clearContext() }
            is CommandEffect.Compact -> compact(effect.focus)
            is CommandEffect.RunUserCommand -> runUserCommand(effect.command)
            CommandEffect.SetPlanMode -> core(words.commands.planOn) { setPlan() }
            CommandEffect.ExportSession -> ui.chooseExportFile()
            CommandEffect.Review -> review()
            CommandEffect.OpenModelSheet -> hooks.openSheet(SessionSheetKind.Model)
            CommandEffect.OpenModeSheet -> hooks.openSheet(SessionSheetKind.Mode)
            CommandEffect.OpenRewindSheet -> hooks.openSheet(SessionSheetKind.Rewind)
            is CommandEffect.OpenScreen -> hooks.openScreen(effect.target, effect.arguments)
            is CommandEffect.Unsupported -> ui.notify(words.commands.notAvailable)
        }
    }

    private suspend fun compact(focus: String) {
        ui.notify(words.compact.compacting)
        core(words.compact.compacted) { connection.compact(focus.ifBlank { null }) }
    }

    private suspend fun runUserCommand(command: String) {
        if (command.isBlank()) {
            ui.notify(words.compact.runMissing)
            return
        }
        val ok =
            withContext(Dispatchers.IO) {
                runCatching { connection.runUserCommand(command) }.isSuccess
            }
        if (ok) hooks.applied() else ui.notify(words.compact.failed)
    }

    private suspend fun review() {
        val gateway = hooks.review
        if (gateway == null) {
            ui.notify(words.review.unavailable)
            return
        }
        hooks.reviewStarted()
        ui.notify(words.review.reviewing)
        try {
            withContext(Dispatchers.IO) { gateway.run(connection.sessionId) }
            hooks.applied()
        } catch (error: ReviewCallException) {
            ui.notify(error.problem.toNotice(words.review))
        } catch (_: Exception) {
            ui.notify(words.review.unavailable)
        } finally {
            hooks.reviewFinished()
        }
    }

    /** Switches to Plan mode, then asks the screen to reload as the mode sheet does. */
    private fun setPlan() {
        connection.settings.setMode(connection.sessionId, SessionMode.PLAN)
        connection.reopen()
    }

    private fun ReviewProblem.toNotice(words: ReviewNotices): String =
        when (this) {
            ReviewProblem.NoModel -> words.noModel
            ReviewProblem.NoChanges -> words.noChanges
            ReviewProblem.Offline -> words.offline
            is ReviewProblem.Provider -> words.provider
            ReviewProblem.Unavailable -> words.unavailable
        }

    @Suppress("TooGenericExceptionCaught")
    private suspend fun core(
        done: String,
        block: () -> Unit,
    ) {
        val ok =
            withContext(Dispatchers.IO) {
                try {
                    block()
                    true
                } catch (_: Exception) {
                    false
                }
            }
        if (ok) hooks.applied()
        ui.notify(if (ok) done else words.compact.failed)
    }
}
