package app.tether

import android.app.Application
import android.os.SystemClock
import android.system.Os
import android.util.Log
import app.tether.core.TlsInit
import app.tether.core.generated.recoverInterruptedSessions
import app.tether.crash.CrashRecorder
import app.tether.di.AppModule
import app.tether.di.LogGateway
import app.tether.di.createProcessLogGateway
import app.tether.di.restoreAtStart
import app.tether.di.runQuietly
import app.tether.platform.createPlatformNotificationChannels
import app.tether.settings.AppLock
import app.tether.settings.SettingsDeps
import app.tether.settings.createTetherChannels
import app.tether.storage.backup.RestoreStartHolder
import app.tether.storage.projects.StorageStartup

private const val TEMP_FOLDER_VARIABLE = "TMPDIR"

/** Application class. Starts the Rust core once per process. */
class TetherApp : Application() {
    lateinit var module: AppModule
        private set

    /** The process logger, held until the core log guard can be released with the process. */
    var logging: LogGateway? = null
        private set

    /** The settings screens' data sources, created once for the process. */
    lateinit var settings: SettingsDeps
        private set

    /** Decides when the lock screen shows. It lives here, so a rotation does not lock the app. */
    lateinit var appLock: AppLock
        private set

    /** The outcome of a restore applied at start. Home reads it once for its banner. */
    val restoreStart = RestoreStartHolder()

    override fun onCreate() {
        super.onCreate()
        configureTempFolder()
        module = AppModule(this)
        TlsInit.init(this) { error ->
            val name = error?.javaClass?.simpleName ?: "NativeInit"
            val message = error?.message ?: "returned false"
            Log.w("Tether", "TLS verifier init failed: $name: $message")
        }
        logging = createProcessLogGateway(this, module.vault)
        CrashRecorder.install(this) { line -> logging?.writeLine(line) }
        restoreAtStart(this, restoreStart)
        recoverInterruptedTurns()
        settings = SettingsDeps(this, module)
        appLock =
            AppLock(
                isEnabled = settings.store::appLockEnabled,
                clock = SystemClock::elapsedRealtime,
            )
        createTetherChannels(this)
        createPlatformNotificationChannels(this)
        module.platform.start()
        module.launchInBackground { module.scheduleGateway.restore() }
        module.launchInBackground { module.connectors.gateway.restore() }
        module.launchInBackground { module.discordConnectors.gateway.restore() }
        module.core.start()
        module.launchInBackground {
            runQuietly({
                module.linuxSetup.configureAtStart(this@TetherApp, module::configureExecutors)
                module.linuxActivity.reportLinuxReady(module.executorsGateway.linuxReady())
            }) {
                Log.w("Tether", "Linux setup failed: ${it.javaClass.simpleName}")
            }
        }
        if (module.updates.automaticChecksEnabled) {
            module.updates.restore()
            module.updates.checkIfDue()
        }
        module.launchInBackground {
            StorageStartup.run(module.storageGateway, System.currentTimeMillis()) {
                Log.w("Tether", "Storage cleanup failed: ${it.javaClass.simpleName}")
            }
        }
    }

    /**
     * Rust finds its temp folder from the TMPDIR variable and falls back to /data/local/tmp on
     * Android, which an app cannot write. The sandbox scratch folders and the archive check live
     * there, so TMPDIR points at the app's cache folder before any core call runs.
     */
    private fun configureTempFolder() {
        runQuietly({ Os.setenv(TEMP_FOLDER_VARIABLE, cacheDir.absolutePath, true) }) {
            Log.w("Tether", "could not set the temp folder: ${it.javaClass.simpleName}")
        }
    }

    /**
     * Marks turns that were running when the last process died as interrupted. It runs once per
     * process, before any session runtime exists, so a runtime built later never changes the
     * status of a turn that is running now.
     */
    private fun recoverInterruptedTurns() {
        runQuietly({ recoverInterruptedSessions(getDatabasePath("tether.db").absolutePath) }) {
            Log.w("Tether", "recovery failed: ${it.javaClass.simpleName}")
        }
    }
}
