package app.tether.storage.reset

import app.tether.storage.DeleteFiles
import app.tether.storage.ProjectStorage
import app.tether.storage.StorageFailure
import app.tether.storage.StorageFailureException
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.concurrent.atomic.AtomicBoolean

/** How long the screen gets to show the final line before the process ends. */
const val RESET_EXIT_DELAY_MS = 600L

/** What a reset did. */
sealed interface ResetResult {
    /**
     * The core data is gone. [bytesFreed] counts the core, cache and preference files.
     * [keystoreCleared] is false when a Keystore entry could not be deleted.
     */
    data class Done(
        val bytesFreed: Long,
        val keystoreCleared: Boolean,
    ) : ResetResult

    /** The core delete failed, so nothing else was touched. */
    data class Failed(
        val failure: StorageFailure,
    ) : ResetResult

    /** Another reset is already running in this process. */
    data object AlreadyRunning : ResetResult
}

/**
 * A project whose files sit outside the app's private storage. Delete all app data keeps these
 * unless the person asks to delete them too.
 */
data class OutsideFolder(
    val projectId: String,
    val name: String,
    val bytes: Long,
)

/** Deletes the app's cache files. Returns the bytes freed. */
fun interface CacheCleaner {
    fun clear(): Long
}

/** Deletes the app's SharedPreferences files. Returns the bytes freed. */
fun interface PreferencesCleaner {
    fun delete(): Long
}

/** Deletes the Keystore entries this app created. Returns false when one could not be deleted. */
fun interface KeystoreCleaner {
    fun delete(): Boolean
}

/** Stops the Linux foreground service if it runs. */
fun interface LinuxStopper {
    fun stop()
}

/** Ends the process. The real one kills the process; tests record the call. */
fun interface ProcessExit {
    fun killProcess()
}

/**
 * Returns the app to a fresh install without uninstalling it. Order: stop Linux, delete the chosen
 * outside project folders, delete the core data, clear the caches, delete the preferences, delete
 * the Keystore entries, then end the process after [RESET_EXIT_DELAY_MS]. A failure stops the
 * reset before the steps after it are touched. The process end runs on [scope], so it still
 * happens if the screen goes away.
 */
@Suppress("LongParameterList") // Six pieces plus the scope. Each one is faked in the tests.
class AppDataReset(
    private val gateway: StorageGateway,
    private val cache: CacheCleaner,
    private val preferences: PreferencesCleaner,
    private val keystore: KeystoreCleaner,
    private val linux: LinuxStopper,
    private val exit: ProcessExit,
    private val scope: CoroutineScope,
) {
    private val started = AtomicBoolean(false)

    /** The projects whose files sit outside the private storage, for the sheet to offer. */
    fun outsideFolders(): List<OutsideFolder> =
        gateway
            .projects()
            .filterNot(ProjectStorage::inPrivateStorage)
            .map { OutsideFolder(it.projectId, it.name, it.filesBytes) }

    /**
     * Runs the reset once. The project folders named in [outsideFolderIds] are deleted first, one
     * by one through the same project delete that guards each folder, so a folder that is too
     * broad or still in use stops the reset before the app data is touched. A second call while
     * it runs returns [ResetResult.AlreadyRunning].
     */
    suspend fun reset(outsideFolderIds: List<String> = emptyList()): ResetResult {
        if (!started.compareAndSet(false, true)) return ResetResult.AlreadyRunning
        linux.stop()
        return try {
            val foldersFreed = outsideFolderIds.sumOf(::deleteFolder)
            finishAfterCore(foldersFreed + gateway.resetAllData().bytesFreed)
        } catch (error: StorageFailureException) {
            started.set(false)
            ResetResult.Failed(error.failure)
        }
    }

    /** Deletes one project with its files. A project that is already gone counts as done. */
    private fun deleteFolder(projectId: String): Long =
        try {
            gateway.deleteProject(projectId, DeleteFiles.Delete).totalFreed
        } catch (error: StorageFailureException) {
            if (error.failure == StorageFailure.NotFound) 0L else throw error
        }

    /** The steps after the core delete. None of them can stop the process end. */
    private fun finishAfterCore(coreFreed: Long): ResetResult {
        val cacheFreed = cache.clear()
        val preferencesFreed = preferences.delete()
        val keystoreCleared = keystore.delete()
        scheduleExit()
        return ResetResult.Done(
            bytesFreed = coreFreed + cacheFreed + preferencesFreed,
            keystoreCleared = keystoreCleared,
        )
    }

    private fun scheduleExit() {
        scope.launch {
            delay(RESET_EXIT_DELAY_MS)
            exit.killProcess()
        }
    }
}
