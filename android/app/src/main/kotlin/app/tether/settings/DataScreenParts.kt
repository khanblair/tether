package app.tether.settings

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BadgeTone
import app.tether.design.components.ListGroup
import app.tether.design.components.ListRow
import app.tether.design.components.StatusBadge
import app.tether.storage.StorageBadge
import app.tether.storage.StorageCategory
import app.tether.workspace.WorkspaceDataPaths

/** Row pieces and labels shared by the Storage screen. */
@Composable
internal fun SizeAndBadge(
    size: String,
    badge: String,
) {
    Column(horizontalAlignment = Alignment.End) {
        SizeText(size)
        StatusBadge(label = badge, tone = BadgeTone.Neutral)
    }
}

@Composable
internal fun categoryMeaning(category: StorageCategory): String =
    stringResource(
        when (category) {
            StorageCategory.Projects -> R.string.storage_meaning_projects
            StorageCategory.Sessions -> R.string.storage_meaning_sessions
            StorageCategory.MemoryVaultSkills -> R.string.storage_meaning_memory
            StorageCategory.LinuxMode -> R.string.storage_meaning_linux
            StorageCategory.SandboxPacks -> R.string.storage_meaning_runtimes
            StorageCategory.Caches -> R.string.storage_meaning_caches
            StorageCategory.RewindData -> R.string.storage_meaning_rewind
            StorageCategory.Keys -> R.string.storage_meaning_keys
        },
    )

@Composable
internal fun badgeLabel(badge: StorageBadge): String =
    stringResource(
        when (badge) {
            StorageBadge.YourData -> R.string.storage_badge_your_data
            StorageBadge.Rebuildable -> R.string.storage_badge_rebuildable
            StorageBadge.Optional -> R.string.storage_badge_optional
            StorageBadge.ContainsKeys -> R.string.storage_badge_contains_keys
        },
    )

/** The system screen for this app's settings, where Clear storage and Uninstall live. */
internal fun appInfoIntent(packageName: String): Intent =
    Intent(
        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
        Uri.fromParts("package", packageName, null),
    )

@Composable
internal fun DataLocations(
    paths: WorkspaceDataPaths,
    usage: StorageUsage,
    sizeOf: (Long?) -> String,
    onOpenWorkspace: () -> Unit,
) {
    ListGroup {
        dataLocations(paths, usage).forEach { location ->
            ListRow(
                title = dataLocationTitle(location.kind),
                subtitle = location.path,
                trailing = { SizeText(sizeOf(location.size)) },
                onClick =
                    if (location.kind == DataLocationKind.Projects) {
                        onOpenWorkspace
                    } else {
                        null
                    },
            )
        }
    }
}

@Composable
internal fun dataLocationTitle(kind: DataLocationKind): String =
    stringResource(
        when (kind) {
            DataLocationKind.Projects -> R.string.workspace_data_projects
            DataLocationKind.Database -> R.string.workspace_data_database
            DataLocationKind.Secrets -> R.string.workspace_data_secrets
            DataLocationKind.Checkpoints -> R.string.workspace_data_checkpoints
            DataLocationKind.Memory -> R.string.workspace_data_memory
            DataLocationKind.Skills -> R.string.workspace_data_skills
            DataLocationKind.Vault -> R.string.workspace_data_vault
            DataLocationKind.CrashReport -> R.string.workspace_data_crash_report
        },
    )

/** A size shown at the end of a row. The row's title carries the name of the item. */
@Composable
internal fun SizeText(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        color = TetherTheme.colors.text2,
    )
}
