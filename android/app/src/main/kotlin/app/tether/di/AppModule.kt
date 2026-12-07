package app.tether.di

import android.content.Context
import android.content.Intent
import android.util.Log
import app.tether.R
import app.tether.appearance.AppearanceController
import app.tether.appearance.PrefsAppearanceStore
import app.tether.artifacts.ArtifactGateway
import app.tether.artifacts.CoreArtifactGateway
import app.tether.artifacts.CoreTextArtifactGateway
import app.tether.artifacts.TextArtifactGateway
import app.tether.core.CoreClient
import app.tether.core.generated.ExecutorPathsView
import app.tether.core.generated.ProjectRuntime
import app.tether.core.generated.ProviderSettings
import app.tether.core.generated.QualityRuntime
import app.tether.core.generated.SessionRuntime
import app.tether.core.generated.StorageRuntime
import app.tether.core.keystoreSecretVault
import app.tether.design.ThemeMode
import app.tether.drawer.DrawerPreferences
import app.tether.files.FilesGateway
import app.tether.files.createFilesGateway
import app.tether.files.createPreviewFilesGateway
import app.tether.git.GitGateway
import app.tether.git.createGitGateway
import app.tether.home.CoreProjectExecutorSource
import app.tether.home.CoreProjectGateway
import app.tether.home.HomeSources
import app.tether.home.ProjectGateway
import app.tether.home.createHomeSources
import app.tether.linux.CoreLinuxShellGateway
import app.tether.linux.LinuxActivity
import app.tether.linux.LinuxBackgroundController
import app.tether.linux.LinuxSetup
import app.tether.linux.LinuxShellGateway
import app.tether.linux.createLinuxServiceController
import app.tether.linux.createLinuxSetup
import app.tether.linux.linuxBackgroundStore
import app.tether.memory.MemoryAreaGateways
import app.tether.memory.PrefsSkillUpkeepNoticeStore
import app.tether.memory.SkillUpkeepNoticeStore
import app.tether.memory.SkillUpkeepRunner
import app.tether.memory.createMemoryAreaGateways
import app.tether.memory.migrateLegacyVault
import app.tether.messages.AppMessages
import app.tether.platform.TetherPlatform
import app.tether.preview.InlinePreviews
import app.tether.preview.PreviewFilesGateway
import app.tether.projectarchive.ProjectArchiveGateway
import app.tether.projectarchive.createProjectArchiveGateway
import app.tether.providers.CoreProviderGateway
import app.tether.providers.ProviderGateway
import app.tether.readiness.CoreReadinessGateway
import app.tether.readiness.ReadinessGateway
import app.tether.runs.CoreRunsGateway
import app.tether.runs.RunsGateway
import app.tether.scheduleplatform.CoreScheduleGateway
import app.tether.scheduleplatform.ScheduleDependencies
import app.tether.session.CoreSessionGateway
import app.tether.session.QuietEvents
import app.tether.session.SessionGateway
import app.tether.session.SessionSettingsGateway
import app.tether.session.SessionStarter
import app.tether.session.StartDrafts
import app.tether.session.compose.CommandsGateway
import app.tether.session.compose.CoreCommandsGateway
import app.tether.session.context.ContextGateway
import app.tether.session.context.CoreContextGateway
import app.tether.session.createSessionSettingsGateway
import app.tether.session.loads.CoreSessionLoadsGateway
import app.tether.session.loads.SessionLoadsGateway
import app.tether.session.servers.ServerProcessRegistry
import app.tether.settings.PrefsSettingsStore
import app.tether.settings.budgets.BudgetsGateway
import app.tether.settings.budgets.createBudgetsGateway
import app.tether.settings.createProjectDefaultsGateway
import app.tether.settings.executors.ExecutorsGateway
import app.tether.settings.github.GithubGateway
import app.tether.settings.github.createGithubGateway
import app.tether.settings.mcp.McpGateway
import app.tether.settings.mcp.createMcpGateway
import app.tether.settings.quality.CoreQualityGateway
import app.tether.settings.quality.QualityGateway
import app.tether.share.CoreShareFileStore
import app.tether.share.ShareInbox
import app.tether.share.ShareIntake
import app.tether.storage.CoreStorageGateway
import app.tether.storage.StorageGateway
import app.tether.theme.PrefsThemeStore
import app.tether.theme.ThemeController
import app.tether.updates.UpdatesController
import app.tether.workspace.CoreWorkspaceGateway
import app.tether.workspace.WorkspaceCapabilities
import app.tether.workspace.WorkspaceGateway
import app.tether.workspace.createWorkspaceCapabilities
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** Hand-wired dependencies. A DI library arrives only when this grows past a screenful. */
class AppModule(
    context: Context,
) {
    val platform = TetherPlatform(context)
    val core: CoreClient = CoreClient()
    val databasePath: String = context.getDatabasePath("tether.db").absolutePath
    val workspacesRoot: String =
        context.filesDir
            .resolve("workspaces")
            .apply { mkdirs() }
            .absolutePath
    val vault = keystoreSecretVault(context.filesDir.resolve("secrets"))

    /** Editable local artifacts and their portable exports. */
    val artifactGateway: ArtifactGateway by lazy {
        CoreArtifactGateway(context.filesDir.resolve("artifacts").absolutePath)
    }

    /** The agent-made text artifacts, in the same folder as [artifactGateway]. */
    val textArtifactGateway: TextArtifactGateway by lazy {
        CoreTextArtifactGateway(context.filesDir.resolve("artifacts").absolutePath)
    }

    /** Scheduled definitions, run history, and Android alarm registration. */
    val scheduleGateway: CoreScheduleGateway by lazy {
        createScheduleGateway(
            context,
            ScheduleDependencies(
                projects = projectGateway,
                providers = providerGateway,
                sessions = sessionSettings,
                sessionHistory = sessionGateway,
                github = githubGateway,
                executors = executorsGateway,
            ),
        )
    }

    /** The Telegram, Discord and Google connectors, each with its screens' gateway. */
    internal val connectors: ConnectorSuite by lazy { ConnectorSuite(context, databasePath, vault) }

    /** Storage sizes, deletes, retention, and removing Linux mode and packs, through the core. */
    val storageGateway: StorageGateway by lazy {
        CoreStorageGateway(
            lazy { StorageRuntime(databasePath, context.filesDir.absolutePath, workspacesRoot) },
        )
    }

    /** The public client ID of the GitHub OAuth app for the device flow. Blank when not set. */
    private val githubClientId: String = context.getString(R.string.github_oauth_client_id)
    val shareInbox = ShareInbox()
    val shareIntake: ShareIntake by lazy {
        ShareIntake(sessionStarter::start, CoreShareFileStore(databasePath, workspacesRoot))
    }
    private val mutablePendingRoute = MutableStateFlow<String?>(null)

    /** A notification's direct link, consumed once after the navigation graph appears. */
    val pendingRoute: StateFlow<String?> = mutablePendingRoute

    fun acceptNavigationIntent(intent: Intent?) {
        val route = scheduleRouteFor(intent) ?: return
        mutablePendingRoute.value = route
    }

    fun consumePendingRoute() {
        mutablePendingRoute.value = null
    }

    /** The provider database opens on the first call, which runs off the main thread. */
    val providerGateway: ProviderGateway =
        CoreProviderGateway(
            lazy { ProviderSettings(context.getDatabasePath("tether.db").absolutePath, vault) },
        )

    /** The project list and creation. The runtime opens on the first call, off the main thread. */
    val projectGateway: ProjectGateway =
        CoreProjectGateway(
            lazy { ProjectRuntime(databasePath, workspacesRoot) },
        )

    /** The private default and the saved root for new projects. */
    val workspaceGateway: WorkspaceGateway =
        CoreWorkspaceGateway(
            lazy { ProjectRuntime(databasePath, workspacesRoot) },
        )

    /** Shared-folder access differs between the full and Play builds. */
    val workspaceCapabilities: WorkspaceCapabilities = createWorkspaceCapabilities()

    /** Linux mode setup differs between the full and Play builds. */
    val linuxSetup: LinuxSetup = createLinuxSetup()

    /** The saved rule for keeping Linux processes alive in the background. */
    val linuxBackground = LinuxBackgroundController(context.linuxBackgroundStore())

    /** Tracks all open Linux shells and session-owned servers for the app process. */
    val linuxActivity: LinuxActivity =
        LinuxActivity(linuxBackground, createLinuxServiceController(context)).also {
            ServerProcessRegistry.setLinuxActivity(it)
        }

    /** Interactive Linux shell calls over the same lazy executor runtime. */
    val linuxShellGateway: LinuxShellGateway by lazy {
        CoreLinuxShellGateway(executorSessionRuntime)
    }

    /** Session lists and creation. The runtime opens on the first call, off the main thread. */
    val sessionGateway: SessionGateway by lazy { CoreSessionGateway(databasePath, vault) }

    /** What a project loads into a session. The runtime opens on the first read. */
    val sessionLoadsGateway: SessionLoadsGateway by lazy {
        CoreSessionLoadsGateway(executorSessionRuntime)
    }

    /**
     * Memory, skills, vault, and approval switches for the Skills and memory screens. An old vault
     * folder is moved into the one the agent uses first, before any session can create files in it.
     */
    val memoryArea: MemoryAreaGateways =
        run {
            migrateLegacyVault(context.filesDir)
            createMemoryAreaGateways(
                context.filesDir,
                databasePath,
                lazy { executorSessionRuntime.value },
            )
        }
    private val skillUpkeepStore: SkillUpkeepNoticeStore =
        PrefsSkillUpkeepNoticeStore(
            context.getSharedPreferences("tether_skill_upkeep", Context.MODE_PRIVATE),
        )

    /** GitHub sign-in, the Git identity, and cloning. The runtime opens on the first call. */
    val githubGateway: GithubGateway by lazy {
        createGithubGateway(databasePath, workspacesRoot, vault, githubClientId)
    }

    /** Runtime packs, Linux mode, project network, and CI runs. Both runtimes open on first use. */
    val executorsGateway: ExecutorsGateway by lazy {
        createExecutorsGateway(databasePath, workspacesRoot, vault, executorSessionRuntime)
    }

    /** The local run history over the same lazy session runtime as executor settings. */
    val runsGateway: RunsGateway by lazy { CoreRunsGateway(executorSessionRuntime) }

    /** The live agent readiness report over the same lazy session runtime. */
    val readinessGateway: ReadinessGateway by lazy {
        CoreReadinessGateway(executorSessionRuntime)
    }

    /** Stores platform executor paths for the Linux and sandbox runtimes. */
    fun configureExecutors(paths: ExecutorPathsView) {
        executorSessionRuntime.value.configureExecutors(paths)
    }

    /** Budget limits and the cost summary. The runtime opens on the first call. */
    val budgetsGateway: BudgetsGateway by lazy { createBudgetsGateway(databasePath) }

    /** Importing a project from a ZIP and exporting one. The runtime opens on the first call. */
    val projectArchiveGateway: ProjectArchiveGateway by lazy {
        createProjectArchiveGateway(databasePath, workspacesRoot)
    }

    /** Git status, branches, history, and diffs of a project. The runtime opens on first use. */
    val gitGateway: GitGateway by lazy { createGitGateway(databasePath, workspacesRoot, vault) }

    /** MCP servers: the list, a server's tools, and adding one. */
    val mcpGateway: McpGateway by lazy { createMcpGateway(databasePath, vault) }

    /** Browsing, previewing, and searching a project's files. */
    val filesGateway: FilesGateway by lazy { createFilesGateway(databasePath, workspacesRoot) }

    /** The file bytes the preview reads. The runtime opens on the first read. */
    val previewFiles: PreviewFilesGateway by lazy {
        createPreviewFilesGateway(databasePath, workspacesRoot)
    }

    /** HTML of the inline previews opened from a session, held in memory only. */
    val inlinePreviews = InlinePreviews()

    /** Model, mode, rename, usage, rewind, and message search for the session screens. */
    val sessionSettings: SessionSettingsGateway by lazy {
        createSessionSettingsGateway(databasePath, vault)
    }

    /** Starts a session in a project, choosing the first provider that has a key. */
    val sessionStarter: SessionStarter by lazy {
        SessionStarter(
            providerGateway,
            sessionGateway,
            projectDefaults = createProjectDefaultsGateway(databasePath, workspacesRoot),
            appDefaults = PrefsSettingsStore(context),
        )
    }

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private val skillUpkeepRunner: SkillUpkeepRunner by lazy {
        SkillUpkeepRunner(memoryArea.skills, skillUpkeepStore)
    }

    init {
        launchInBackground { skillUpkeepRunner.runIfDue() }
    }

    /** Announces that sessions were archived, restored, or deleted. The lists read again. */
    val sessionChanges: SessionChanges = SessionChanges()

    /** The message typed on Home, held until the new session's screen takes it and sends it. */
    val startDrafts: StartDrafts = StartDrafts()

    /**
     * Runs [block] on the app's own scope, off the main thread. It finishes even when the screen
     * that started it has gone.
     */
    fun launchInBackground(block: suspend () -> Unit) {
        appScope.launch(Dispatchers.IO) { block() }
    }

    /**
     * Runs [block] off the main thread, for native work such as closing a runtime. A failure is
     * logged by its class name and does not escape.
     */
    fun closeInBackground(block: () -> Unit) {
        appScope.launch(Dispatchers.IO) {
            runQuietly(block) { Log.w(TAG, "close failed: ${it.javaClass.simpleName}") }
        }
    }

    /** The data behind the home screens: projects and sessions. Debug and release builds differ. */
    val home: HomeSources =
        createHomeSources(
            projects = projectGateway,
            sessions = sessionGateway,
            git = gitGateway,
            executors =
                CoreProjectExecutorSource(lazy { ProjectRuntime(databasePath, workspacesRoot) }),
            chatLabel = context.getString(R.string.chat_row_label),
        )

    /** The update flow shared by the Needs attention list and About screen. */
    val updates: UpdatesController by lazy { createUpdatesController(context, appScope) }

    /** The theme choice. It is saved in preferences and applies at once. */
    val theme = ThemeController(PrefsThemeStore(context))

    /** The theme choice, read by the activity. */
    val themeMode: StateFlow<ThemeMode> = theme.mode

    fun setThemeMode(mode: ThemeMode) {
        theme.set(mode)
    }

    /** The appearance choices: interface size, text size and accent. Saved at once. */
    val appearance = AppearanceController(PrefsAppearanceStore(context))

    /** Messages for the snackbar host, such as the toast after a test event. */
    val messages = AppMessages()

    /** Saved optional drawer items, shared by the drawer and its settings page. */
    val drawerPreferences by lazy {
        DrawerPreferences(databasePath, appScope) {
            messages.show(context.getString(R.string.drawer_save_failed))
        }
    }

    /** The quality gate limits. The runtime opens on the first read. */
    val qualityGateway: QualityGateway by lazy {
        CoreQualityGateway(lazy { QualityRuntime(databasePath, workspacesRoot) })
    }

    /** The command list behind the Help screen. The runtime opens on the first read. */
    val commandsGateway: CommandsGateway by lazy { CoreCommandsGateway(executorSessionRuntime) }

    /** The context breakdown behind the Context screen. The runtime opens on the first read. */
    val contextGateway: ContextGateway by lazy { CoreContextGateway(executorSessionRuntime) }

    private val executorSessionRuntime: Lazy<SessionRuntime> =
        lazy { SessionRuntime(databasePath, vault, QuietEvents) }
}

private const val TAG = "Tether"

/** Runs [block]. A failure goes to [onFailure] and does not escape. */
@Suppress("TooGenericExceptionCaught")
internal fun runQuietly(
    block: () -> Unit,
    onFailure: (Exception) -> Unit,
) {
    try {
        block()
    } catch (failure: Exception) {
        onFailure(failure)
    }
}
