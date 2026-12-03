package app.tether.storage.backup

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** The shortest passphrase the app accepts. The core only rejects an empty one. */
const val MIN_PASSPHRASE_LENGTH = 8

/** The extension of a Tether backup file. */
const val BACKUP_EXTENSION = "tetherbackup"

/**
 * What the create step sends to the core. [projectIds] is null for every project. [includeHistory]
 * keeps the chat history in the backup. [passphrase] is null for a plain backup.
 */
data class BackupRequest(
    val projectIds: List<String>?,
    val includeHistory: Boolean,
    val passphrase: String?,
)

/** A backup that was written and checked. */
data class BackupSummary(
    val bytes: Long,
    val files: Long,
    val encrypted: Boolean,
    val projectCount: Long,
    val sessionCount: Long,
    val messageCount: Long,
)

/** A project inside a backup. [bytes] is its size in the backup. */
data class BackupProject(
    val projectId: String,
    val name: String,
    val bytes: Long,
)

/**
 * A verified backup. [missingKeys] are the credential references the backup could not carry,
 * because keys never leave the phone that made them.
 */
data class BackupPreview(
    val createdAtMs: Long,
    val appVersion: String,
    val schemaVersion: Long,
    val projects: List<BackupProject>,
    val sessionCount: Long,
    val messageCount: Long,
    val encrypted: Boolean,
    val missingKeys: List<String>,
)

/** What a staged restore will apply. */
data class RestorePlan(
    val projects: List<BackupProject>,
    val sessionCount: Long,
    val messageCount: Long,
)

/** What applying a staged restore did at app start. */
data class RestoreApplied(
    val recovered: Boolean,
    val projectCount: Long,
)

/** Why a backup call failed, in plain terms the screens can map to text. */
enum class BackupFailure {
    InvalidPath,
    InvalidSelection,
    NotABackup,
    WrongPassphrase,
    PassphraseRequired,
    Corrupt,
    UnsupportedSchema,
    Busy,
    NoPendingRestore,
    Io,
    Other,
}

/** A backup call that failed. [failure] says why. */
class BackupFailureException(
    val failure: BackupFailure,
    cause: Throwable? = null,
) : Exception(failure.name, cause)

/** The file name for a new backup, using the day in [zone] for the moment [epochMs]. */
fun backupFileName(
    epochMs: Long,
    zone: ZoneId,
): String {
    val day = Instant.ofEpochMilli(epochMs).atZone(zone).toLocalDate()
    return "tether-backup-${DateTimeFormatter.ISO_LOCAL_DATE.format(day)}.$BACKUP_EXTENSION"
}
