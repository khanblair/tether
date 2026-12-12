package app.tether.nav

import android.net.Uri
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.di.AppModule
import app.tether.schedules.ScheduleDetailScreen
import app.tether.schedules.ScheduleEditorScreen
import app.tether.schedules.ScheduleLibraryScreen

/** Scheduled task library, editor, and durable run history. */
internal fun NavGraphBuilder.scheduleRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(Route.Schedules.path) {
        ScheduleLibraryScreen(
            gateway = module.scheduleGateway,
            onBack = nav::back,
            onNewTask = { nav.open("schedules/new") },
            onOpenTask = { id -> nav.open(schedulePath(id)) },
        )
    }
    composable("schedules/new") {
        ScheduleEditorScreen(
            gateway = module.scheduleGateway,
            taskId = null,
            onBack = nav::back,
            onSaved = { id -> nav.openAfterBack(schedulePath(id)) },
            onOpenProviders = { nav.go(Route.Providers) },
        )
    }
    composable(
        route = "schedules/{taskId}/edit",
        arguments = listOf(navArgument("taskId") { type = NavType.StringType }),
    ) { entry ->
        ScheduleEditorScreen(
            gateway = module.scheduleGateway,
            taskId = requireNotNull(entry.arguments?.getString("taskId")),
            onBack = nav::back,
            onSaved = { id -> nav.openAfterBack(schedulePath(id)) },
            onOpenProviders = { nav.go(Route.Providers) },
        )
    }
    composable(
        route = "schedules/{taskId}",
        arguments = listOf(navArgument("taskId") { type = NavType.StringType }),
    ) { entry ->
        val id = requireNotNull(entry.arguments?.getString("taskId"))
        ScheduleDetailScreen(
            gateway = module.scheduleGateway,
            taskId = id,
            onBack = nav::back,
            onEdit = { nav.open("${schedulePath(id)}/edit") },
            onOpenSession = { sessionId -> nav.open("session/${Uri.encode(sessionId)}") },
            onDeleted = nav::back,
        )
    }
}

internal fun schedulePath(id: String): String = "schedules/${Uri.encode(id)}"
