package app.tether.drawer

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.TetherSheet
import app.tether.design.components.TetherTextButton
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage

/** Controls the optional drawer items. Routes remain available when hidden. */
@Composable
fun DrawerSettingsScreen(
    preferences: DrawerPreferences,
    onBack: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.drawer_edit), onBack = onBack) {
        DrawerToggles(preferences)
    }
}

/**
 * The bottom sheet the pencil in the drawer opens: the same switches as Settings, Edit drawer, so a
 * change shows in the drawer behind it at once. The switches scroll, so a short window or large
 * text still reaches Restore defaults.
 */
@Composable
fun DrawerEditSheet(
    preferences: DrawerPreferences,
    onDismiss: () -> Unit,
) {
    TetherSheet(title = stringResource(R.string.drawer_edit), onDismiss = onDismiss) {
        Column(
            modifier =
                Modifier
                    .weight(1f, fill = false)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = TetherSpace.space4),
            verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
        ) {
            DrawerToggles(preferences)
        }
    }
}

/** The switch for each optional drawer item and Restore defaults. Screen and sheet share it. */
@Composable
private fun DrawerToggles(preferences: DrawerPreferences) {
    val visibility by preferences.visibility.collectAsStateWithLifecycle()
    ListGroup {
        DrawerToggle(R.string.drawer_projects, visibility.projects) { on ->
            preferences.update { it.copy(projects = on) }
        }
        DrawerToggle(R.string.drawer_attention, visibility.attention) { on ->
            preferences.update { it.copy(attention = on) }
        }
        DrawerToggle(R.string.drawer_usage, visibility.cost) { on ->
            preferences.update { it.copy(cost = on) }
        }
        DrawerToggle(R.string.drawer_runs, visibility.runs) { on ->
            preferences.update { it.copy(runs = on) }
        }
        DrawerToggle(R.string.drawer_artifacts, visibility.artifacts) { on ->
            preferences.update { it.copy(artifacts = on) }
        }
        DrawerToggle(R.string.drawer_schedules, visibility.schedules) { on ->
            preferences.update { it.copy(schedules = on) }
        }
        DrawerToggle(R.string.drawer_skills, visibility.skills) { on ->
            preferences.update { it.copy(skills = on) }
        }
        DrawerToggle(R.string.drawer_sessions, visibility.sessions) { on ->
            preferences.update { it.copy(sessions = on) }
        }
    }
    TetherTextButton(
        label = stringResource(R.string.drawer_restore_defaults),
        onClick = preferences::restoreDefaults,
    )
}

@Composable
private fun DrawerToggle(
    @StringRes label: Int,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    val text = stringResource(label)
    ListRow(
        title = text,
        trailing = {
            Switch(
                checked = checked,
                onCheckedChange = onChange,
                modifier = Modifier.semantics { contentDescription = text },
            )
        },
    )
}
