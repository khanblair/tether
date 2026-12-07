package app.tether.search

import androidx.annotation.StringRes
import androidx.compose.ui.graphics.vector.ImageVector
import app.tether.R
import app.tether.design.Clock
import app.tether.design.TetherIcons

/** The heading and chip name of [group]. */
@StringRes
fun groupLabelRes(group: SearchGroup): Int =
    when (group) {
        SearchGroup.Sessions -> R.string.search_group_sessions
        SearchGroup.Projects -> R.string.search_group_projects
        SearchGroup.Files -> R.string.search_group_files
        SearchGroup.Artifacts -> R.string.search_group_artifacts
        SearchGroup.Notes -> R.string.search_group_notes
        SearchGroup.Schedules -> R.string.search_group_schedules
        SearchGroup.Settings -> R.string.search_group_settings
    }

/** The icon at the start of each row of [group]. Each one already exists in the design system. */
fun groupIcon(group: SearchGroup): ImageVector =
    when (group) {
        SearchGroup.Sessions -> TetherIcons.Activity
        SearchGroup.Projects -> TetherIcons.Folder
        SearchGroup.Files -> TetherIcons.FileText
        SearchGroup.Artifacts -> TetherIcons.FilePen
        SearchGroup.Notes -> TetherIcons.Brain
        SearchGroup.Schedules -> TetherIcons.Clock
        SearchGroup.Settings -> TetherIcons.Settings
    }
