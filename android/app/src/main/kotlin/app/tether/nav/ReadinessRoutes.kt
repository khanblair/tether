package app.tether.nav

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.di.AppModule
import app.tether.home.ProjectPickerSheet
import app.tether.home.ProjectSummary
import app.tether.readiness.ReadinessIssueKind
import app.tether.readiness.ReadinessScreen
import app.tether.readiness.ReadinessViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.net.URLEncoder

/** The Agent readiness screen route. */
const val AGENT_READINESS_ROUTE = "agent-readiness"

private const val PROJECT_ID_ARGUMENT = "projectId"
private const val AGENT_READINESS_ROUTE_PATTERN =
    "$AGENT_READINESS_ROUTE?$PROJECT_ID_ARGUMENT={$PROJECT_ID_ARGUMENT}"

/** Builds the readiness route for a session's project, or without a selected project. */
fun readinessPath(projectId: String?): String =
    projectId?.let { "$AGENT_READINESS_ROUTE?$PROJECT_ID_ARGUMENT=${encodeProjectId(it)}" }
        ?: AGENT_READINESS_ROUTE

internal fun encodeProjectId(projectId: String): String =
    URLEncoder.encode(projectId, "UTF-8").replace("+", "%20")

/**
 * Maps each core issue category to its existing setup screen. The Linux and network fixes open
 * the screen for [projectId], the project the readiness screen is showing.
 */
fun fixRoute(
    kind: ReadinessIssueKind,
    projectId: String?,
): String? =
    when (kind) {
        ReadinessIssueKind.LinuxNotSetUp,
        ReadinessIssueKind.LinuxNeedsRepair,
        ReadinessIssueKind.NetworkOff,
        -> executorsPath(projectId)
        ReadinessIssueKind.GithubSignedOut,
        ReadinessIssueKind.IdentityNotSet,
        -> SETTINGS_GITHUB_ROUTE
        ReadinessIssueKind.NoRepository -> null
        ReadinessIssueKind.WorkspaceUnavailable -> Route.Projects.path
    }

/** Registers Agent readiness for Settings and for the `/doctor` command. */
internal fun NavGraphBuilder.readinessRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(
        route = AGENT_READINESS_ROUTE_PATTERN,
        arguments =
            listOf(
                navArgument(PROJECT_ID_ARGUMENT) {
                    type = NavType.StringType
                    nullable = true
                    defaultValue = null
                },
            ),
    ) { entry ->
        ReadinessRoute(
            module = module,
            nav = nav,
            initialProjectId = entry.arguments?.getString(PROJECT_ID_ARGUMENT),
        )
    }
}

@Composable
private fun ReadinessRoute(
    module: AppModule,
    nav: TetherNav,
    initialProjectId: String?,
) {
    val projects by produceState<List<ProjectSummary>?>(null) {
        value =
            withContext(Dispatchers.IO) {
                runCatching {
                    module.home.projects
                        .projects()
                        .sortedByDescending { it.lastActivityAt }
                }.getOrDefault(emptyList())
            }
    }
    var selectedId by rememberSaveable { mutableStateOf(initialProjectId) }
    var pickerOpen by rememberSaveable { mutableStateOf(false) }
    val model: ReadinessViewModel =
        viewModel(factory = ReadinessViewModel.factory(module.readinessGateway))
    LaunchedEffect(projects, initialProjectId) {
        if (selectedId == null) selectedId = initialProjectId ?: projects?.firstOrNull()?.id
    }
    LaunchedEffect(model, selectedId) { model.selectProject(selectedId) }
    val projectName = projects?.firstOrNull { it.id == selectedId }?.name
    ReadinessScreen(
        viewModel = model,
        projectName = projectName,
        onBack = nav::back,
        onOpenProjectPicker = { pickerOpen = true },
        canFix = { issue -> fixRoute(issue.kind, selectedId) != null },
        onFix = { issue -> fixRoute(issue.kind, selectedId)?.let(nav::open) },
    )
    if (pickerOpen && projects != null) {
        ProjectPickerSheet(
            projects = projects.orEmpty(),
            selectedId = selectedId,
            onSelect = { id ->
                selectedId = id
                pickerOpen = false
            },
            onDismiss = { pickerOpen = false },
        )
    }
}
