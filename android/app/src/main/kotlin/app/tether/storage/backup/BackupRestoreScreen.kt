package app.tether.storage.backup

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.settings.SettingsPage

/** The "Backup and restore" screen under Settings > Storage: a Create card, then a Restore card. */
@Composable
fun BackupRestoreScreen(
    create: BackupCreateViewModel,
    restore: BackupRestoreViewModel,
    onBack: () -> Unit,
) {
    SettingsPage(title = stringResource(R.string.backup_title), onBack = onBack) {
        BackupCreateCard(viewModel = create)
        BackupRestoreCard(viewModel = restore)
    }
}
