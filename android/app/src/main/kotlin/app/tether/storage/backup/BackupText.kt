package app.tether.storage.backup

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import app.tether.R
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

/** The text for a backup failure. Every failure has its own line. */
@Composable
fun backupFailureText(failure: BackupFailure): String =
    stringResource(
        when (failure) {
            BackupFailure.InvalidPath -> R.string.backup_error_invalid_path
            BackupFailure.InvalidSelection -> R.string.backup_error_invalid_selection
            BackupFailure.NotABackup -> R.string.backup_error_not_backup
            BackupFailure.WrongPassphrase -> R.string.backup_error_wrong_passphrase
            BackupFailure.PassphraseRequired -> R.string.backup_error_passphrase_required
            BackupFailure.Corrupt -> R.string.backup_error_corrupt
            BackupFailure.UnsupportedSchema -> R.string.backup_error_unsupported
            BackupFailure.Busy -> R.string.backup_error_busy
            BackupFailure.NoPendingRestore -> R.string.backup_error_no_pending
            BackupFailure.Io -> R.string.backup_error_io
            BackupFailure.Other -> R.string.backup_error_other
        },
    )

/** The one-time Home banner text for a start-time restore. Null when there is no banner. */
@Composable
fun restoreBannerText(banner: RestoreBanner): String =
    when (banner) {
        is RestoreBanner.Finished -> stringResource(R.string.backup_banner_finished)
        is RestoreBanner.Failed ->
            stringResource(R.string.backup_banner_failed, backupFailureText(banner.failure))
    }

/** A backup's creation time as a date and time in [zone], for example "Dec 3, 2026, 9:00 AM". */
fun formatBackupDate(
    epochMs: Long,
    zone: ZoneId,
): String =
    DateTimeFormatter
        .ofLocalizedDateTime(FormatStyle.MEDIUM)
        .withZone(zone)
        .format(Instant.ofEpochMilli(epochMs))
