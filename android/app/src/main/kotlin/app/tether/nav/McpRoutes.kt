package app.tether.nav

import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavType
import androidx.navigation.compose.composable
import androidx.navigation.navArgument
import app.tether.di.AppModule
import app.tether.settings.mcp.AddMcpServerRoute
import app.tether.settings.mcp.AddMcpServerViewModel
import app.tether.settings.mcp.AddStdioMcpServerRoute
import app.tether.settings.mcp.AddStdioMcpServerViewModel
import app.tether.settings.mcp.ImportMcpConfigRoute
import app.tether.settings.mcp.ImportMcpConfigViewModel
import app.tether.settings.mcp.McpServer
import app.tether.settings.mcp.McpServerDetailScreen
import app.tether.settings.mcp.McpServerDetailViewModel
import app.tether.settings.mcp.McpServersScreen
import app.tether.settings.mcp.McpServersViewModel
import app.tether.settings.mcp.McpSignInViewModel
import app.tether.settings.mcp.McpTransport

private const val MCP_SERVER_ROUTE = "settings/mcp/{serverId}"

internal fun mcpServerPath(serverId: String) = "settings/mcp/${Uri.encode(serverId)}"

/** The MCP server list, with its add sheet, and one server's detail screen. */
internal fun NavGraphBuilder.mcpRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_MCP_ROUTE) { McpListRoute(module, nav) }
    composable(
        MCP_SERVER_ROUTE,
        arguments = listOf(navArgument("serverId") { type = NavType.StringType }),
    ) { entry ->
        McpServerDetailRoute(module, nav, entry.arguments?.getString("serverId").orEmpty())
    }
}

/**
 * One server's detail screen, with its edit sheet. The sheet opens over the detail screen, and a
 * save reloads the server. Each open gets a new view model, so a second edit starts clean.
 */
@Composable
private fun McpServerDetailRoute(
    module: AppModule,
    nav: TetherNav,
    serverId: String,
) {
    val detail: McpServerDetailViewModel =
        viewModel(
            key = serverId,
            factory = McpServerDetailViewModel.factory(serverId, module.mcpGateway),
        )
    val signIn: McpSignInViewModel =
        viewModel(key = serverId, factory = McpSignInViewModel.factory(module.mcpGateway))
    var editing by remember { mutableStateOf<McpServer?>(null) }
    var editSession by remember { mutableIntStateOf(0) }
    McpServerDetailScreen(
        viewModel = detail,
        signIn = signIn,
        onBack = nav::back,
        onRemoved = nav::back,
        onEdit = { server ->
            editSession += 1
            editing = server
        },
    )
    editing?.let { server ->
        McpEditSheet(
            module = module,
            server = server,
            key = "edit-$serverId-$editSession",
            onDone = {
                editing = null
                detail.reload()
            },
        )
    }
}

/** The edit sheet for [server]: the stdio form for a stdio server, the HTTPS form otherwise. */
@Composable
private fun McpEditSheet(
    module: AppModule,
    server: McpServer,
    key: String,
    onDone: () -> Unit,
) {
    if (server.transport == McpTransport.Stdio) {
        AddStdioMcpServerRoute(
            viewModel =
                viewModel(
                    key = key,
                    factory = AddStdioMcpServerViewModel.factory(module.mcpGateway, server),
                ),
            onDone = onDone,
        )
    } else {
        AddMcpServerRoute(
            viewModel =
                viewModel(
                    key = key,
                    factory = AddMcpServerViewModel.factory(module.mcpGateway, server),
                ),
            onDone = onDone,
        )
    }
}

/** The list reloads each time it comes back to the front, so a removed server is gone. */
@Composable
private fun McpListRoute(
    module: AppModule,
    nav: TetherNav,
) {
    val list: McpServersViewModel =
        viewModel(factory = McpServersViewModel.factory(module.mcpGateway))
    var adding by remember { mutableStateOf(false) }
    var addingStdio by remember { mutableStateOf(false) }
    var importing by remember { mutableStateOf(false) }
    var importSession by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(list) {
        list.reload()
        onPauseOrDispose {}
    }
    McpServersScreen(
        viewModel = list,
        onBack = nav::back,
        onOpenServer = { nav.open(mcpServerPath(it)) },
        onAddServer = { adding = true },
        onAddStdioServer = { addingStdio = true },
        onImportConfig = {
            importSession += 1
            importing = true
        },
    )
    if (adding) {
        AddMcpServerRoute(
            viewModel = viewModel(factory = AddMcpServerViewModel.factory(module.mcpGateway)),
            onDone = {
                adding = false
                list.reload()
            },
        )
    }
    if (importing) {
        ImportMcpConfigRoute(
            viewModel =
                viewModel(
                    key = "import-$importSession",
                    factory = ImportMcpConfigViewModel.factory(module.mcpGateway),
                ),
            onDone = {
                importing = false
                list.reload()
            },
        )
    }
    if (addingStdio) {
        AddStdioMcpServerRoute(
            viewModel =
                viewModel(factory = AddStdioMcpServerViewModel.factory(module.mcpGateway)),
            onDone = {
                addingStdio = false
                list.reload()
            },
        )
    }
}
