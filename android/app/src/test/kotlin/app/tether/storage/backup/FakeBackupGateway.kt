package app.tether.storage.backup

/**
 * A backup gateway in memory. An encrypted [preview] needs [correctPassphrase]: a missing one
 * throws [BackupFailure.PassphraseRequired] and a wrong one throws [BackupFailure.WrongPassphrase].
 * Set [corrupt] to make every check fail as a damaged file. Every call is recorded in [calls].
 */
class FakeBackupGateway(
    var summary: BackupSummary =
        BackupSummary(
            bytes = 2_048L,
            files = 4L,
            encrypted = false,
            projectCount = 2L,
            sessionCount = 1L,
            messageCount = 5L,
        ),
    var preview: BackupPreview =
        BackupPreview(
            createdAtMs = 0L,
            appVersion = "1.0",
            schemaVersion = 3L,
            projects =
                listOf(
                    BackupProject("p1", "Api", 100L),
                    BackupProject("p2", "Web", 200L),
                ),
            sessionCount = 1L,
            messageCount = 5L,
            encrypted = false,
            missingKeys = emptyList(),
        ),
    var plan: RestorePlan = RestorePlan(emptyList(), sessionCount = 1L, messageCount = 5L),
    var correctPassphrase: String? = null,
    var corrupt: Boolean = false,
    var createFailure: BackupFailure? = null,
    var stageFailure: BackupFailure? = null,
) : BackupGateway {
    /** The names of the calls made, in order. */
    val calls = mutableListOf<String>()

    /** The request of the last create call. */
    var lastRequest: BackupRequest? = null

    /** The project selection of the last stage call. Null means every project. */
    var lastSelection: List<String>? = null

    /** The passphrase of the last stage call. */
    var lastStagePassphrase: String? = null

    override fun createBackup(
        destPath: String,
        request: BackupRequest,
    ): BackupSummary {
        calls += "create:$destPath"
        lastRequest = request
        createFailure?.let { throw BackupFailureException(it) }
        return summary
    }

    override fun inspectBackup(
        path: String,
        passphrase: String?,
    ): BackupPreview {
        calls += "inspect:$path"
        if (corrupt) throw BackupFailureException(BackupFailure.Corrupt)
        if (preview.encrypted) {
            if (passphrase == null) throw BackupFailureException(BackupFailure.PassphraseRequired)
            if (passphrase != correctPassphrase) {
                throw BackupFailureException(BackupFailure.WrongPassphrase)
            }
        }
        return preview
    }

    override fun stageRestore(
        path: String,
        passphrase: String?,
        selection: List<String>?,
    ): RestorePlan {
        calls += "stage:$path"
        lastSelection = selection
        lastStagePassphrase = passphrase
        stageFailure?.let { throw BackupFailureException(it) }
        return plan
    }

    override fun cancelStagedRestore() {
        calls += "cancel"
    }
}
