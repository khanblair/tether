package app.tether.nav

import android.content.Context
import android.content.Intent
import android.provider.Settings
import android.text.format.Formatter
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import app.tether.MainActivity
import app.tether.R
import app.tether.TetherApp
import app.tether.appearance.AppearanceScreen
import app.tether.di.AppModule
import app.tether.di.createReviewGateway
import app.tether.drawer.DrawerSettingsScreen
import app.tether.readiness.AndroidBatteryStateSource
import app.tether.readiness.BatteryGuidanceScreen
import app.tether.readiness.BatteryGuidanceViewModel
import app.tether.settings.DataScreen
import app.tether.settings.DataViewModel
import app.tether.settings.ModelDefaultsDependencies
import app.tether.settings.ModelDefaultsScreen
import app.tether.settings.ModelDefaultsViewModel
import app.tether.settings.NotificationsScreen
import app.tether.settings.NotificationsViewModel
import app.tether.settings.PermissionsScreen
import app.tether.settings.PermissionsViewModel
import app.tether.settings.PrivacyScreen
import app.tether.settings.PrivacyViewModel
import app.tether.settings.ProfileScreen
import app.tether.settings.ProfileViewModel
import app.tether.settings.SettingsDeps
import app.tether.storage.reset.ResetViewModel
import app.tether.storage.reset.appDataResetFor
import app.tether.storage.resources.ResourceUsageCard
import app.tether.storage.resources.ResourceUsageViewModel
import app.tether.workspace.WorkspaceScreen
import app.tether.workspace.WorkspaceViewModel
import app.tether.workspace.suggestedWorkspacePath

/** The settings area's routes. Each row of the main Settings list opens one of these. */
const val SETTINGS_PROFILE_ROUTE = "settings/profile"
const val SETTINGS_MODELS_ROUTE = "settings/models"
const val SETTINGS_PERMISSIONS_ROUTE = "settings/permissions"
const val SETTINGS_EXECUTORS_ROUTE = "settings/executors"
const val SETTINGS_GITHUB_ROUTE = "settings/github"
const val SETTINGS_MCP_ROUTE = "settings/mcp"
const val SETTINGS_QUALITY_ROUTE = "settings/quality"
const val SETTINGS_BUDGETS_ROUTE = "settings/budgets"
const val SETTINGS_CONNECTORS_ROUTE = "settings/connectors"
const val SETTINGS_TELEGRAM_ROUTE = "settings/connectors/telegram"
const val SETTINGS_DISCORD_ROUTE = "settings/connectors/discord"
const val SETTINGS_GOOGLE_ROUTE = "settings/connectors/google"
const val SETTINGS_NOTIFICATIONS_ROUTE = "settings/notifications"
const val SETTINGS_PRIVACY_ROUTE = "settings/privacy"
const val SETTINGS_DATA_ROUTE = "settings/data"
const val SETTINGS_APPEARANCE_ROUTE = "settings/appearance"
const val SETTINGS_DRAWER_ROUTE = "settings/drawer"
const val SETTINGS_WORKSPACE_ROUTE = "settings/workspace"
const val SETTINGS_BATTERY_ROUTE = "settings/battery"

/** Skills and memory. Area A3 changes this constant when its screens exist. */
const val SKILLS_MEMORY_ROUTE = "settings/skills-memory"

/**
 * Registers every screen of the settings area except the main list, which [settingsRoutes] owns.
 */
internal fun NavGraphBuilder.settingsAreaRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    profileAndModelRoutes(module, nav)
    permissionRoutes(module, nav)
    systemRoutes(module, nav)
}

/** The profile and the models screens. */
private fun NavGraphBuilder.profileAndModelRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_PROFILE_ROUTE) {
        val deps = settingsDepsOf(LocalContext.current)
        ProfileScreen(
            viewModel =
                viewModel(
                    factory = viewModelFactory { initializer { ProfileViewModel(deps.store) } },
                ),
            onBack = nav::back,
        )
    }
    composable(SETTINGS_MODELS_ROUTE) {
        val deps = settingsDepsOf(LocalContext.current)
        ModelDefaultsScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                ModelDefaultsViewModel(
                                    deps.store,
                                    ModelDefaultsDependencies(
                                        providers = module.providerGateway,
                                        catalog = deps.models,
                                        projects = module.projectGateway,
                                        defaults = deps.projectDefaults,
                                        review = createReviewGateway(module),
                                    ),
                                )
                            }
                        },
                ),
            onBack = nav::back,
            onOpenProviders = { nav.go(Route.Providers) },
        )
    }
}

/** The permissions screen. It offers no Bypass default: Bypass is turned on inside a session. */
private fun NavGraphBuilder.permissionRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_PERMISSIONS_ROUTE) {
        val deps = settingsDepsOf(LocalContext.current)
        PermissionsScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                PermissionsViewModel(
                                    store = deps.store,
                                    projects = module.projectGateway,
                                    defaults = deps.projectDefaults,
                                )
                            }
                        },
                ),
            onBack = nav::back,
        )
    }
}

/** The notifications, privacy, and data screens. */
private fun NavGraphBuilder.systemRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    appearanceAndBatteryRoutes(module, nav)
    drawerAndWorkspaceRoutes(module, nav)
    notificationAndPrivacyRoutes(nav)
    dataRoutes(module, nav)
    storageProjectsRoutes(module, nav)
    storageRetentionRoutes(module, nav)
    storageMachineRoutes(module, nav)
    storageBackupRoutes(module, nav)
}

/** The appearance and battery guidance screens. */
private fun NavGraphBuilder.appearanceAndBatteryRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_APPEARANCE_ROUTE) {
        AppearanceScreen(module = module, onBack = nav::back)
    }
    composable(SETTINGS_BATTERY_ROUTE) {
        val context = LocalContext.current
        BatteryGuidanceScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                BatteryGuidanceViewModel(
                                    manufacturer = android.os.Build.MANUFACTURER,
                                    brand = android.os.Build.BRAND,
                                    source = AndroidBatteryStateSource(context),
                                )
                            }
                        },
                ),
            onBack = nav::back,
        )
    }
}

/** The drawer and workspace screens. */
private fun NavGraphBuilder.drawerAndWorkspaceRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_DRAWER_ROUTE) {
        DrawerSettingsScreen(module.drawerPreferences, onBack = nav::back)
    }
    workspaceRoutes(module, nav)
}

/** The notification and privacy screens. */
private fun NavGraphBuilder.notificationAndPrivacyRoutes(nav: TetherNav) {
    composable(SETTINGS_NOTIFICATIONS_ROUTE) {
        val deps = settingsDepsOf(LocalContext.current)
        val context = LocalContext.current
        NotificationsScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                NotificationsViewModel(
                                    deps.notifications,
                                    deps.runGlimpse,
                                )
                            }
                        },
                ),
            onBack = nav::back,
            onOpenChannel = { channelId ->
                context.startActivity(channelSettingsIntent(context, channelId))
            },
            onOpenAppSettings = { context.startActivity(appNotificationSettingsIntent(context)) },
        )
    }
    composable(SETTINGS_PRIVACY_ROUTE) {
        val deps = settingsDepsOf(LocalContext.current)
        val activity = LocalActivity.current as? MainActivity
        val lockTitle = stringResource(R.string.settings_area_lock_prompt)
        PrivacyScreen(
            viewModel =
                viewModel(
                    factory = viewModelFactory { initializer { PrivacyViewModel(deps.store) } },
                ),
            onBack = nav::back,
            onTurnOnLock = { onPassed ->
                activity?.authenticateForKeyReveal(
                    title = lockTitle,
                    onSuccess = onPassed,
                    onError = {},
                )
            },
        )
    }
}

/** The workspace location screen. */
private fun NavGraphBuilder.workspaceRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_WORKSPACE_ROUTE) {
        val context = LocalContext.current
        val deps = settingsDepsOf(context)
        WorkspaceScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                WorkspaceViewModel(
                                    gateway = module.workspaceGateway,
                                    sharedFolderAllowed =
                                        module.workspaceCapabilities.sharedFolderAllowed,
                                    initialAllFilesAccessGranted =
                                        module.workspaceCapabilities.allFilesAccessGranted(context),
                                    suggestedPath = suggestedWorkspacePath(),
                                    paths = deps.storage::paths,
                                )
                            }
                        },
                ),
            capabilities = module.workspaceCapabilities,
            onBack = nav::back,
        )
    }
}

/** The storage screen. Its clear action confirms first, then reports through the snackbar. */
private fun NavGraphBuilder.dataRoutes(
    module: AppModule,
    nav: TetherNav,
) {
    composable(SETTINGS_DATA_ROUTE) {
        val appContext = LocalContext.current.applicationContext
        val deps = settingsDepsOf(appContext)
        val resetViewModel = resetViewModelFor(appContext, module)
        val resetState by resetViewModel.state.collectAsStateWithLifecycle()
        val resourceViewModel: ResourceUsageViewModel =
            viewModel(factory = resourceUsageFactory(appContext))
        DataScreen(
            viewModel =
                viewModel(
                    factory =
                        viewModelFactory {
                            initializer {
                                DataViewModel(
                                    deps.storage,
                                    onCacheCleared = { freed ->
                                        module.messages.show(
                                            appContext.getString(
                                                R.string.settings_area_cache_cleared_amount,
                                                Formatter.formatShortFileSize(appContext, freed),
                                            ),
                                        )
                                    },
                                    appStats = deps.appStats,
                                )
                            }
                        },
                ),
            onBack = nav::back,
            onOpenWorkspace = { nav.open(SETTINGS_WORKSPACE_ROUTE) },
            onOpenCategory = { category -> openStorageCategory(nav, category) },
            onOpenUpdates = { nav.go(Route.About) },
            resetState = resetState,
            onReset = resetViewModel::confirm,
            onResetSheetOpened = resetViewModel::loadFolders,
            onDeleteFoldersChange = resetViewModel::setDeleteFolders,
            onOpenBackup = { nav.open(SETTINGS_BACKUP_ROUTE) },
            resourceCard = { ResourceUsageCard(resourceViewModel) },
            logGateway = (appContext as TetherApp).logging,
            messages = module.messages,
        )
    }
}

/** The settings of the running app, created once by [TetherApp]. */
internal fun settingsDepsOf(context: Context): SettingsDeps =
    (context.applicationContext as TetherApp).settings

/** The system screen for one notification channel of this app. */
private fun channelSettingsIntent(
    context: Context,
    channelId: String,
): Intent =
    Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
        .putExtra(Settings.EXTRA_CHANNEL_ID, channelId)

/** The system notification screen for this app. */
private fun appNotificationSettingsIntent(context: Context): Intent =
    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)

/** The view model behind Delete all app data, built once for the Storage screen. */
@Composable
private fun resetViewModelFor(
    appContext: Context,
    module: AppModule,
): ResetViewModel =
    viewModel(
        factory =
            viewModelFactory {
                initializer { ResetViewModel(appDataResetFor(appContext, module.storageGateway)) }
            },
    )
