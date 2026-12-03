package app.tether.di

import android.content.Context
import app.tether.core.generated.BackupRuntime
import app.tether.storage.backup.BackupGateway
import app.tether.storage.backup.CoreBackupGateway

/**
 * Builds the in-app backup gateway over the core's runtime. The runtime is built on first use
 * from the app's files folder and database path, so it is cheap to create per screen.
 */
internal fun createBackupGateway(context: Context): BackupGateway =
    CoreBackupGateway(
        lazy {
            BackupRuntime(
                context.filesDir.absolutePath,
                context.getDatabasePath("tether.db").absolutePath,
            )
        },
    )
