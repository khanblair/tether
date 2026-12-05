package app.tether.nav

import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.di.AppModule
import app.tether.session.context.ContextScreen
import app.tether.session.context.ContextViewModel
import app.tether.session.context.HelpScreen
import app.tether.session.context.HelpViewModel

/** The Help screen that `/help` opens. */
const val HELP_ROUTE = "commands/help"

/** The Context screen that `/context` opens. The argument is the session id, encoded. */
const val CONTEXT_ROUTE = "commands/context/{sessionId}"

/** The path of the Context screen for [sessionId]. */
fun contextPath(sessionId: String) = "commands/context/${Uri.encode(sessionId)}"

/** The two read-only screens behind the `/context` and `/help` commands. */
internal fun NavGraphBuilder.commandInfoRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(CONTEXT_ROUTE) { entry ->
        val sessionId = entry.arguments?.getString("sessionId").orEmpty()
        val context: ContextViewModel =
            viewModel(
                key = "context/$sessionId",
                factory = ContextViewModel.factory(module.contextGateway, sessionId),
            )
        val state by context.state.collectAsStateWithLifecycle()
        ContextScreen(state = state, onRetry = context::retry, onBack = nav::back)
    }
    composable(HELP_ROUTE) {
        val help: HelpViewModel =
            viewModel(factory = HelpViewModel.factory(module.commandsGateway))
        val state by help.state.collectAsStateWithLifecycle()
        HelpScreen(state = state, onRetry = help::retry, onBack = nav::back)
    }
}
