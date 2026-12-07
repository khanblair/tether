package app.tether.session

import app.tether.core.generated.PermissionModeView
import app.tether.core.generated.ProviderView
import app.tether.providers.ProviderGateway
import app.tether.settings.AppDefaultSource
import app.tether.settings.DefaultModel
import app.tether.settings.ProjectDefaults
import app.tether.settings.ProjectDefaultsGateway
import kotlinx.coroutines.CancellationException

/** The outcome of [SessionStarter.start]. */
sealed interface StartResult {
    /** A session was created and is ready to open. */
    data class Started(
        val sessionId: String,
    ) : StartResult

    /** No provider has a saved key. No session was created. */
    data object NoKey : StartResult

    /** The first provider with a key has no saved model. No session was created. */
    data object NoModels : StartResult

    /** A gateway call threw before a session was created. No session was created. */
    data object Failed : StartResult
}

/**
 * What was picked on Home for the session about to start. A null part uses the saved default, and
 * Bypass is never taken from it.
 */
data class StartChoice(
    val model: DefaultModel? = null,
    val mode: SessionMode? = null,
)

/** The model and mode shown before a new session is created. */
data class SessionStartPreview(
    val modelId: String?,
    val mode: SessionMode,
    val provider: ProviderView? = null,
)

/** Starts a session and describes the values it will use. */
interface SessionStartGateway {
    /** Resolves the model and mode without creating a session. A null [projectId] is a chat. */
    fun preview(
        projectId: String?,
        choice: StartChoice = StartChoice(),
    ): SessionStartPreview

    /** Creates a session in [projectId]. */
    fun start(
        projectId: String,
        choice: StartChoice = StartChoice(),
    ): StartResult

    /** Creates a chat: a session with no project, with the app's defaults unless [choice] says. */
    fun startChat(choice: StartChoice = StartChoice()): StartResult
}

/**
 * Starts a plain chat session in a project. The model comes from the first of these that is set
 * and has a saved key: the project's default, the app default, then the first provider in
 * [ProviderView] order that has a key, with that provider's first saved model. A default whose
 * provider has no key is skipped. The permission mode is the project's default, else the app's;
 * when neither is saved the core's own mode stays. The app's thinking effort is applied when it is
 * not the model default. Blocking: call it off the main thread.
 */
class SessionStarter(
    private val providers: ProviderGateway,
    private val sessions: SessionGateway,
    private val projectDefaults: ProjectDefaultsGateway? = null,
    private val appDefaults: AppDefaultSource? = null,
) : SessionStartGateway {
    /** Resolves the model and mode without creating a session. */
    override fun preview(
        projectId: String?,
        choice: StartChoice,
    ): SessionStartPreview {
        val resolved = resolve(projectId, choice)
        val model = resolved.choice ?: firstKeyedChoice()
        return SessionStartPreview(
            modelId = model?.modelId,
            provider = model?.provider,
            mode = resolved.mode ?: SessionMode.ACCEPT_EDITS,
        )
    }

    /** Creates the session in [projectId], or says why it could not. */
    override fun start(
        projectId: String,
        choice: StartChoice,
    ): StartResult = begin(projectId, choice)

    /**
     * Creates a chat, or says why it could not. A chat has no project, so only the app's saved
     * model, mode, and effort apply, unless [choice] sets the model or mode.
     */
    override fun startChat(choice: StartChoice): StartResult = begin(null, choice)

    @Suppress("TooGenericExceptionCaught")
    private fun begin(
        projectId: String?,
        choice: StartChoice,
    ): StartResult =
        try {
            val resolved = resolve(projectId, choice)
            if (resolved.choice != null) {
                createStarted(
                    projectId,
                    resolved.choice.provider,
                    resolved.choice.modelId,
                    resolved.mode,
                    resolved.effort,
                )
            } else {
                firstKeyedStart(projectId, resolved.mode, resolved.effort)
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            StartResult.Failed
        }

    private fun resolve(
        projectId: String?,
        choice: StartChoice,
    ): ResolvedStart {
        val project = projectId?.let { projectDefaults?.load(it) }
        return ResolvedStart(
            choice =
                savedChoice(choice.model)
                    ?: savedChoice(project?.model())
                    ?: savedChoice(appDefaults?.defaultModel()),
            mode = choice.mode ?: project?.mode ?: appDefaults?.savedDefaultMode(),
            effort = appDefaults?.savedDefaultEffort(),
        )
    }

    private fun firstKeyedStart(
        projectId: String?,
        mode: SessionMode?,
        effort: ThinkingEffort?,
    ): StartResult {
        val provider =
            ProviderView.entries.firstOrNull { providers.hasKey(it) }
                ?: return StartResult.NoKey
        val model = sessions.defaultModel(provider)?.trim()?.takeIf(String::isNotEmpty)
        return if (model == null) {
            StartResult.NoModels
        } else {
            createStarted(projectId, provider, model, mode, effort)
        }
    }

    private fun firstKeyedChoice(): DefaultModel? {
        val provider = ProviderView.entries.firstOrNull { providers.hasKey(it) } ?: return null
        val model = sessions.defaultModel(provider)?.trim()?.takeIf(String::isNotEmpty)
        return model?.let { DefaultModel(provider, it) }
    }

    /**
     * Creates the session, then applies [mode] and [effort]. Bypass is never applied from a saved
     * default, so the core's own mode stays. A null [effort] is the model default and makes no
     * call. A refused mode or effort call does not fail the start: the session still exists.
     */
    private fun createStarted(
        projectId: String?,
        provider: ProviderView,
        modelId: String,
        mode: SessionMode?,
        effort: ThinkingEffort?,
    ): StartResult {
        val sessionId =
            if (projectId == null) {
                sessions.createChatSession(provider, modelId)
            } else {
                sessions.createSession(projectId, provider, modelId)
            }
        if (mode != null && mode != SessionMode.BYPASS) applyMode(sessionId, mode)
        if (effort != null) applyEffort(sessionId, effort)
        return StartResult.Started(sessionId)
    }

    /** Sets [effort] on a new session. A refused call is ignored, and the model default stays. */
    @Suppress("TooGenericExceptionCaught")
    private fun applyEffort(
        sessionId: String,
        effort: ThinkingEffort,
    ) {
        try {
            sessions.setEffort(sessionId, effort)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The session keeps the model's own default effort.
        }
    }

    /** Sets [mode] on a new session. A refused call is ignored, and the core's mode stays. */
    @Suppress("TooGenericExceptionCaught")
    private fun applyMode(
        sessionId: String,
        mode: SessionMode,
    ) {
        try {
            sessions.setMode(sessionId, PermissionModeView.valueOf(mode.name))
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The core keeps its own default mode, which is the safest one to run in.
        }
    }

    /**
     * The saved model, with its id trimmed, when its provider has a key and the id is not blank.
     */
    private fun savedChoice(model: DefaultModel?): DefaultModel? {
        val id = model?.modelId?.trim() ?: return null
        return if (id.isNotEmpty() && providers.hasKey(model.provider)) {
            DefaultModel(model.provider, id)
        } else {
            null
        }
    }
}

private data class ResolvedStart(
    val choice: DefaultModel?,
    val mode: SessionMode?,
    val effort: ThinkingEffort?,
)

/** The project's model as one value, or null when either half is missing. */
private fun ProjectDefaults.model(): DefaultModel? =
    if (provider != null && modelId != null) DefaultModel(provider, modelId) else null
