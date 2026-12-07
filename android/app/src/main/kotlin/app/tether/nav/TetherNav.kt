package app.tether.nav

import androidx.compose.material3.DrawerState
import androidx.navigation.NavHostController
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The navigation actions the screens share. Each one is a plain call on the controller. */
internal class TetherNav(
    private val controller: NavHostController,
    private val drawer: DrawerState,
    private val scope: CoroutineScope,
) {
    fun go(route: Route) = open(route.path)

    fun open(path: String) {
        controller.navigate(path)
    }

    /** Returns from a form and opens its saved detail without leaving the form on Back. */
    fun openAfterBack(path: String) {
        controller.popBackStack()
        controller.navigate(path) { launchSingleTop = true }
    }

    fun back() {
        controller.popBackStack()
    }

    /**
     * Opens a top-level destination from the drawer. Screens above Home are cleared, so Back from
     * the destination goes to Home. Home itself pops back to its own entry.
     */
    fun goTopLevel(route: Route) {
        if (route == Route.Home) {
            controller.popBackStack(Route.Home.path, inclusive = false)
            return
        }
        controller.navigate(route.path) {
            popUpTo(Route.Home.path) { inclusive = false }
            launchSingleTop = true
        }
    }

    /**
     * Opens Home and clears the rest of the back stack, including the start destination, so Home
     * is the only screen and Back leaves the app.
     */
    fun openHomeAsRoot() {
        controller.navigate(Route.Home.path) {
            popUpTo(controller.graph.startDestinationId) { inclusive = true }
        }
    }

    /**
     * Opens Home as a new chat: an empty composer with no project chosen and no draft. Home is
     * rebuilt, so what was typed or picked there is dropped. Back from it leaves the app.
     */
    fun newChat() {
        controller.navigate(Route.Home.path) {
            popUpTo(controller.graph.startDestinationId) { inclusive = true }
        }
    }

    /** Opens [path] and removes [removing] from the back stack, so Back skips it. */
    fun replace(
        path: String,
        removing: Route,
    ) {
        controller.navigate(path) {
            popUpTo(removing.path) { inclusive = true }
        }
    }

    fun openDrawer() {
        scope.launch { drawer.open() }
    }

    /** Closes the drawer first, then runs [action]. */
    fun closeThen(action: () -> Unit) {
        scope.launch {
            drawer.close()
            action()
        }
    }
}
