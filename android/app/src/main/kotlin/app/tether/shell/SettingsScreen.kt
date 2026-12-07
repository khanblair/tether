package app.tether.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.R
import app.tether.appearance.Appearance
import app.tether.appearance.AppearanceSummaryLabels
import app.tether.appearance.TEXT_FOLLOW_SYSTEM
import app.tether.appearance.appearanceRowSummary
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherTopBar
import app.tether.design.tokens.TetherSpace
import app.tether.di.AppModule
import app.tether.nav.Route
import app.tether.nav.SETTINGS_PROFILE_ROUTE
import app.tether.settings.SettingsDeps
import app.tether.settings.SettingsRowsViewModel
import app.tether.settings.SettingsSummaryViewModel
import app.tether.updates.UpdatesUiState

/**
 * The main Settings page. It has labeled sections, and each row opens its own screen.
 */
@Composable
fun SettingsScreen(
    module: AppModule,
    settings: SettingsDeps,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenProviders: () -> Unit,
    onOpenAbout: () -> Unit,
) {
    val summaryModel: SettingsSummaryViewModel =
        viewModel(
            factory =
                viewModelFactory {
                    initializer {
                        SettingsSummaryViewModel(
                            settings.store,
                            settings.notifications,
                            settings.storage,
                        )
                    }
                },
        )
    val summary by summaryModel.state.collectAsStateWithLifecycle()
    val rowsModel: SettingsRowsViewModel =
        viewModel(
            factory =
                viewModelFactory {
                    initializer {
                        SettingsRowsViewModel(
                            module.githubGateway,
                            module.mcpGateway,
                            module.memoryArea.skills,
                            module.budgetsGateway,
                        )
                    }
                },
        )
    val rows by rowsModel.state.collectAsStateWithLifecycle()
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        summaryModel.refresh()
        rowsModel.refresh()
    }
    val mode by module.themeMode.collectAsStateWithLifecycle()
    val appearance by module.appearance.appearance.collectAsStateWithLifecycle()
    val updateState by module.updates.state.collectAsStateWithLifecycle()
    Scaffold(
        containerColor = TetherTheme.colors.bg,
        topBar = {
            TetherTopBar(
                title = stringResource(Route.Settings.title),
                navigationIcon = { BackButton(onBack) },
            )
        },
    ) { padding ->
        Column(
            modifier =
                Modifier
                    .padding(padding)
                    .verticalScroll(rememberScrollState())
                    .padding(TetherSpace.space4)
                    .fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            ListGroup {
                ListRow(
                    title =
                        summary.profileName.ifEmpty {
                            stringResource(
                                R.string.settings_area_profile_unset_title,
                            )
                        },
                    subtitle = stringResource(R.string.settings_area_profile_subtitle),
                    trailing = { ChevronIcon() },
                    onClick = { onOpen(SETTINGS_PROFILE_ROUTE) },
                )
            }
            ModelsSettingsSection(summary, rows, onOpen, onOpenProviders)
            ToolsSettingsSection(rows, onOpen)
            ConnectionsSettingsSection(onOpen)
            AppSettingsSection(appearanceSummary(mode, appearance), summary, onOpen)
            PrivacySettingsSection(summary, onOpen)
            ListGroup {
                UpdatesRow(state = updateState, onClick = onOpenAbout)
            }
        }
    }
}

@Composable
private fun appearanceSummary(
    mode: ThemeMode,
    appearance: Appearance,
): String {
    val themeName =
        stringResource(
            when (mode) {
                ThemeMode.System -> R.string.settings_theme_system
                ThemeMode.Light -> R.string.settings_theme_light
                ThemeMode.Dark -> R.string.settings_theme_dark
            },
        )
    val themeSummary = stringResource(R.string.appearance_theme_summary, themeName)
    val textLabel =
        if (appearance.textPercent == TEXT_FOLLOW_SYSTEM) {
            stringResource(R.string.appearance_text_follows_system)
        } else {
            stringResource(R.string.appearance_text_summary, appearance.textPercent)
        }
    val interfaceLabel =
        stringResource(R.string.appearance_interface_summary, appearance.interfacePercent)
    return appearanceRowSummary(
        mode = mode,
        appearance = appearance,
        labels =
            AppearanceSummaryLabels(
                theme = { themeSummary },
                followsSystem = textLabel,
                textPercent = { textLabel },
                interfacePercent = { interfaceLabel },
            ),
    )
}

/** The About and updates entry. Its subtitle names the new version when one is known. */
@Composable
private fun UpdatesRow(
    state: UpdatesUiState,
    onClick: () -> Unit,
) {
    val version = state.newerVersion
    val subtitle =
        when {
            state.developmentBuild -> stringResource(R.string.dev_build_settings_subtitle)
            state.updateAvailable && version != null ->
                stringResource(R.string.settings_about_update_available, version)
            else -> stringResource(R.string.settings_about_version, state.currentVersion)
        }
    ListRow(
        title = stringResource(R.string.settings_about_title),
        subtitle = subtitle,
        trailing = { ChevronIcon() },
        onClick = onClick,
    )
}
