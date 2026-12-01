package app.tether.storage.reset

import android.content.Context
import android.os.Process
import app.tether.core.KeystoreSecretsPlatform
import app.tether.linux.ServiceAction
import app.tether.linux.createLinuxServiceController
import app.tether.settings.clearContents
import app.tether.settings.directorySize
import app.tether.storage.StorageGateway
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import java.io.File
import java.io.IOException
import java.security.KeyStore
import java.security.KeyStoreException
import java.util.Collections

private const val ANDROID_KEYSTORE = "AndroidKeyStore"

/** The folder where Android keeps the preview WebView data, under the app data folder. */
private const val WEBVIEW_FOLDER = "app_webview"

private const val PREFERENCES_FOLDER = "shared_prefs"
private const val PREFERENCES_SUFFIX = ".xml"

/** The Keystore aliases this app created. Only these are deleted. Add a new alias here. */
val APP_KEY_ALIASES: Set<String> = setOf(KeystoreSecretsPlatform.DEFAULT_ALIAS)

/** The reset's view of the Keystore: list the aliases and delete one. */
interface KeyEntryStore {
    fun aliases(): List<String>

    fun delete(alias: String)
}

/** The Android Keystore, opened fresh on each call. */
class AndroidKeyEntryStore : KeyEntryStore {
    private fun store(): KeyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }

    override fun aliases(): List<String> = Collections.list(store().aliases())

    override fun delete(alias: String) {
        store().deleteEntry(alias)
    }
}

/** Deletes only the [appAliases] that exist in [store]. Other entries are never touched. */
class AppKeystoreCleaner(
    private val store: KeyEntryStore,
    private val appAliases: Set<String> = APP_KEY_ALIASES,
) : KeystoreCleaner {
    @Suppress("SwallowedException") // A Keystore error becomes false, which the reset records.
    override fun delete(): Boolean =
        try {
            store
                .aliases()
                .filter { it in appAliases }
                .forEach { store.delete(it) }
            true
        } catch (_: KeyStoreException) {
            false
        } catch (_: IOException) {
            false
        }
}

/**
 * Deletes the contents of the app's cache folder and of [extraFolders] (the preview WebView data
 * lives in one), not the folders themselves. Links are never followed. Returns the bytes that
 * were there.
 */
class ContextCacheCleaner(
    private val cacheDir: File,
    private val extraFolders: List<File> = emptyList(),
) : CacheCleaner {
    override fun clear(): Long =
        (listOf(cacheDir) + extraFolders).sumOf { folder ->
            val bytes = directorySize(folder)
            clearContents(folder)
            bytes
        }
}

/** Deletes every SharedPreferences file in the app's data folder and nothing else. */
class ContextPreferencesCleaner(
    private val context: Context,
) : PreferencesCleaner {
    override fun delete(): Long {
        val folder = File(context.applicationInfo.dataDir, PREFERENCES_FOLDER)
        val files = folder.listFiles { file -> file.name.endsWith(PREFERENCES_SUFFIX) }.orEmpty()
        return files.sumOf { file ->
            val name = file.name.removeSuffix(PREFERENCES_SUFFIX)
            val bytes = file.length()
            if (context.deleteSharedPreferences(name)) bytes else 0L
        }
    }
}

/** Stops the Linux foreground service through the same bridge the app uses. */
class ServiceLinuxStopper(
    private val context: Context,
) : LinuxStopper {
    @Suppress("SwallowedException") // A service that cannot start now needs no stop.
    override fun stop() {
        try {
            createLinuxServiceController(context).apply(ServiceAction.Stop)
        } catch (_: IllegalStateException) {
            // The service cannot start in the background, so it is not running either.
        }
    }
}

/** Builds the real reset for the route layer. The end of the process runs on its own scope. */
fun appDataResetFor(
    context: Context,
    gateway: StorageGateway,
): AppDataReset =
    AppDataReset(
        gateway = gateway,
        cache =
            ContextCacheCleaner(
                context.cacheDir,
                listOf(File(context.applicationInfo.dataDir, WEBVIEW_FOLDER)),
            ),
        preferences = ContextPreferencesCleaner(context),
        keystore = AppKeystoreCleaner(AndroidKeyEntryStore()),
        linux = ServiceLinuxStopper(context),
        exit = ProcessExit { Process.killProcess(Process.myPid()) },
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Default),
    )
