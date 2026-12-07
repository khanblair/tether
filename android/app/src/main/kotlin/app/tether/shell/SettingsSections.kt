package app.tether.shell

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.Palette
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.SectionTitle
import app.tether.design.components.TetherIcon
import app.tether.design.tokens.TetherSpace
import app.tether.nav.AGENT_READINESS_ROUTE
import app.tether.nav.SETTINGS_APPEARANCE_ROUTE
import app.tether.nav.SETTINGS_BATTERY_ROUTE
import app.tether.nav.SETTINGS_BUDGETS_ROUTE
import app.tether.nav.SETTINGS_CONNECTORS_ROUTE
import app.tether.nav.SETTINGS_DATA_ROUTE
import app.tether.nav.SETTINGS_DRAWER_ROUTE
import app.tether.nav.SETTINGS_EXECUTORS_ROUTE
import app.tether.nav.SETTINGS_GITHUB_ROUTE
import app.tether.nav.SETTINGS_MCP_ROUTE
import app.tether.nav.SETTINGS_MODELS_ROUTE
import app.tether.nav.SETTINGS_NOTIFICATIONS_ROUTE
import app.tether.nav.SETTINGS_PERMISSIONS_ROUTE
import app.tether.nav.SETTINGS_PRIVACY_ROUTE
import app.tether.nav.SETTINGS_QUALITY_ROUTE
import app.tether.nav.SKILLS_MEMORY_ROUTE
import app.tether.session.labelRes
import app.tether.settings.SettingsRowsState
import app.tether.settings.SettingsSummary

/**
 * A labeled section of the Settings page: a heading above one [ListGroup]. The heading is a
 * TalkBack heading through [SectionTitle].
 */
@Composable
internal fun SettingsSection(
    heading: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space1),
    ) {
        SectionTitle(text = heading)
        ListGroup(content = content)
    }
}

/** Models: the providers, the default model, permissions, and budgets. */
@Composable
internal fun ModelsSettingsSection(
    summary: SettingsSummary,
    rows: SettingsRowsState,
    onOpen: (String) -> Unit,
    onOpenProviders: () -> Unit,
) {
    SettingsSection(stringResource(R.string.settings_section_models)) {
        ListRow(
            title = stringResource(R.string.providers_title),
            subtitle = stringResource(R.string.providers_settings_subtitle),
            trailing = { ChevronIcon() },
            onClick = onOpenProviders,
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_models),
            subtitle =
                summary.defaultModel?.modelId
                    ?: stringResource(R.string.settings_area_list_models_unset),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_MODELS_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_permissions),
            subtitle =
                stringResource(
                    R.string.settings_area_list_permissions_mode,
                    stringResource(summary.defaultMode.labelRes()),
                ),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_PERMISSIONS_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_budgets),
            subtitle = rowSubtitle(rows.budgets),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_BUDGETS_ROUTE) },
        )
    }
}

/** Tools and agent: skills, MCP servers, executors, readiness, the quality gate, and GitHub. */
@Composable
internal fun ToolsSettingsSection(
    rows: SettingsRowsState,
    onOpen: (String) -> Unit,
) {
    SettingsSection(stringResource(R.string.settings_section_tools)) {
        ListRow(
            title = stringResource(R.string.settings_area_list_skills),
            subtitle = rowSubtitle(rows.skills),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SKILLS_MEMORY_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_mcp),
            subtitle = rowSubtitle(rows.mcp),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_MCP_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_executors),
            subtitle = stringResource(R.string.settings_area_list_executors_body),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_EXECUTORS_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_readiness),
            subtitle = stringResource(R.string.settings_area_list_readiness_body),
            trailing = { ChevronIcon() },
            onClick = { onOpen(AGENT_READINESS_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_quality),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_QUALITY_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_github),
            subtitle = rowSubtitle(rows.github),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_GITHUB_ROUTE) },
        )
    }
}

/** Connections: the chat connectors. */
@Composable
internal fun ConnectionsSettingsSection(onOpen: (String) -> Unit) {
    SettingsSection(stringResource(R.string.settings_section_connections)) {
        ListRow(
            title = stringResource(R.string.settings_area_list_connectors),
            subtitle = stringResource(R.string.settings_area_list_connectors_body),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_CONNECTORS_ROUTE) },
        )
    }
}

/**
 * App: appearance, notifications, keep Tether running, and the drawer editor. The appearance
 * subtitle comes in as text because it is built from the theme and text settings.
 */
@Composable
internal fun AppSettingsSection(
    appearanceSubtitle: String,
    summary: SettingsSummary,
    onOpen: (String) -> Unit,
) {
    SettingsSection(stringResource(R.string.settings_section_app)) {
        ListRow(
            title = stringResource(R.string.appearance_title),
            subtitle = appearanceSubtitle,
            leading = {
                TetherIcon(
                    icon = TetherIcons.Palette,
                    contentDescription = null,
                    tint = TetherTheme.colors.text2,
                )
            },
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_APPEARANCE_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_notifications),
            subtitle =
                stringResource(
                    if (summary.notificationsOn) {
                        R.string.settings_area_list_notifications_on
                    } else {
                        R.string.settings_area_list_notifications_off
                    },
                ),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_NOTIFICATIONS_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_battery),
            subtitle = stringResource(R.string.settings_area_list_battery_body),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_BATTERY_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.drawer_edit),
            subtitle = stringResource(R.string.drawer_edit_description),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_DRAWER_ROUTE) },
        )
    }
}

/** Privacy and data: the app lock and the storage screen. */
@Composable
internal fun PrivacySettingsSection(
    summary: SettingsSummary,
    onOpen: (String) -> Unit,
) {
    SettingsSection(stringResource(R.string.settings_section_privacy)) {
        ListRow(
            title = stringResource(R.string.settings_area_list_privacy),
            subtitle =
                stringResource(
                    if (summary.appLock) {
                        R.string.settings_area_list_privacy_on
                    } else {
                        R.string.settings_area_list_privacy_off
                    },
                ),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_PRIVACY_ROUTE) },
        )
        ListRow(
            title = stringResource(R.string.settings_area_list_data),
            subtitle = dataSubtitle(summary.storageBytes),
            trailing = { ChevronIcon() },
            onClick = { onOpen(SETTINGS_DATA_ROUTE) },
        )
    }
}

@Composable
private fun dataSubtitle(bytes: Long?): String =
    bytes?.let {
        stringResource(
            R.string.settings_area_data_used,
            Formatter.formatShortFileSize(LocalContext.current, it),
        )
    } ?: stringResource(R.string.settings_area_data_unknown)

@Composable
internal fun ChevronIcon() {
    TetherIcon(
        icon = TetherIcons.ChevronRight,
        contentDescription = null,
        tint = TetherTheme.colors.text3,
    )
}
