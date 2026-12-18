package app.tether

import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalDensity
import androidx.core.content.edit
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.tether.appearance.LocalToolDetails
import app.tether.appearance.effectiveDensity
import app.tether.design.TetherTheme
import app.tether.greeting.LocalGreetingSource
import app.tether.nav.TetherNavHost
import app.tether.settings.AppLockLayers
import app.tether.settings.POST_NOTIFICATIONS
import app.tether.settings.shouldUseSecureWindow
import app.tether.share.shouldRetakeShare
import kotlinx.coroutines.launch
import androidx.compose.ui.graphics.Color as ComposeColor

/** The single activity. All screens are Compose destinations. */
class MainActivity : ComponentActivity() {
    /**
     * Asks the system for a biometric check before a saved key is shown, or before a session
     * changes to Bypass. [title] defaults to the key reveal title. On Android 11 and later the
     * screen lock PIN, pattern, or password is also accepted, so a phone with no enrolled
     * fingerprint can still pass the check. [onError] runs for a cancel and for a failure alike.
     */
    fun authenticateForKeyReveal(
        title: String? = null,
        onSuccess: () -> Unit,
        onError: () -> Unit,
    ) {
        val builder =
            BiometricPrompt
                .Builder(
                    this,
                ).setTitle(title ?: getString(R.string.settings_reveal_auth_title))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or
                    BiometricManager.Authenticators.DEVICE_CREDENTIAL,
            )
        } else {
            builder.setNegativeButton(
                getString(R.string.settings_cancel),
                mainExecutor,
            ) { _, _ -> onError() }
        }
        builder.build().authenticate(
            CancellationSignal(),
            mainExecutor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(
                    result: BiometricPrompt.AuthenticationResult,
                ) {
                    onSuccess()
                }

                override fun onAuthenticationError(
                    errorCode: Int,
                    errString: CharSequence,
                ) {
                    onError()
                }
            },
        )
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val settings = (application as TetherApp).settings.store
        applyScreenCaptureProtection(settings.hideInScreenshots())
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                settings.hideInScreenshotsChanges.collect(::applyScreenCaptureProtection)
            }
        }
        requestNotificationsOnFirstRun()
        val module = (application as TetherApp).module
        // A recreation (rotation, theme or locale change, process restore) hands back the launch
        // intent again. The first launch already used it, so a restored activity must not, with
        // one exception: Android ended the process while a share waited for a project, and the
        // new process has an empty inbox, so it takes the share from the intent again.
        if (savedInstanceState == null) {
            module.shareInbox.accept(intent, contentResolver)
            module.acceptNavigationIntent(intent)
        } else if (
            shouldRetakeShare(
                wasPending = savedInstanceState.getBoolean(STATE_SHARE_PENDING),
                hasPending = module.shareInbox.pending.value != null,
            )
        ) {
            module.shareInbox.accept(intent, contentResolver)
        }
        setContent {
            val mode by module.themeMode.collectAsStateWithLifecycle()
            val locked by (application as TetherApp).appLock.locked.collectAsStateWithLifecycle()
            val appearance by module.appearance.appearance.collectAsStateWithLifecycle()
            CompositionLocalProvider(
                LocalDensity provides effectiveDensity(LocalDensity.current, appearance),
                LocalGreetingSource provides module.greetings,
                LocalToolDetails provides appearance.toolDetails,
            ) {
                TetherTheme(
                    mode = mode,
                    accent = appearance.accentArgb?.let { ComposeColor(it) },
                ) {
                    SystemBars(dark = TetherTheme.isDark)
                    AppLockLayers(locked = locked, onUnlock = ::requestUnlock) {
                        TetherNavHost(module = module, updatePromptAllowed = !locked)
                    }
                }
            }
        }
    }

    private fun applyScreenCaptureProtection(hideInScreenshots: Boolean) {
        if (shouldUseSecureWindow(hideInScreenshots)) {
            window.setFlags(
                WindowManager.LayoutParams.FLAG_SECURE,
                WindowManager.LayoutParams.FLAG_SECURE,
            )
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    /** Requests Android 13 notification permission once; denied permission does not block runs. */
    private fun requestNotificationsOnFirstRun() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            checkSelfPermission(POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val preferences = getPreferences(MODE_PRIVATE)
        if (preferences.getBoolean(NOTIFICATION_PERMISSION_PROMPTED, false)) return
        preferences.edit { putBoolean(NOTIFICATION_PERMISSION_PROMPTED, true) }
        requestPermissions(arrayOf(POST_NOTIFICATIONS), NOTIFICATION_PERMISSION_REQUEST)
    }

    override fun onStart() {
        super.onStart()
        (application as TetherApp).module.platform.setAppForeground(true)
        (application as TetherApp).module.linuxActivity.setAppVisible(true)
        (application as TetherApp).appLock.onStarted()
    }

    override fun onResume() {
        super.onResume()
        // The prompt opens by itself, so a locked app does not wait for a tap on Unlock.
        if ((application as TetherApp).appLock.takeAutoPrompt()) requestUnlock()
    }

    override fun onStop() {
        (application as TetherApp).module.platform.setAppForeground(false)
        (application as TetherApp).appLock.onStopped()
        (application as TetherApp).module.linuxActivity.setAppVisible(false)
        super.onStop()
    }

    /**
     * Runs the biometric check for the app lock. A pass unlocks; a cancel or a failure keeps it.
     */
    private fun requestUnlock() {
        val appLock = (application as TetherApp).appLock
        appLock.beginPrompt()
        authenticateForKeyReveal(
            title = getString(R.string.settings_area_unlock_prompt),
            onSuccess = { appLock.endPrompt(unlocked = true) },
            onError = { appLock.endPrompt(unlocked = false) },
        )
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        val pending =
            (application as TetherApp)
                .module.shareInbox.pending.value
        outState.putBoolean(STATE_SHARE_PENDING, pending != null)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        (application as TetherApp).module.shareInbox.accept(intent, contentResolver)
        (application as TetherApp).module.acceptNavigationIntent(intent)
    }

    /** Keeps system bar icons readable when the in-app theme differs from the system theme. */
    @Composable
    private fun SystemBars(dark: Boolean) {
        DisposableEffect(dark) {
            val style = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark }
            enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            onDispose {}
        }
    }

    private companion object {
        const val STATE_SHARE_PENDING = "share_pending"
        const val NOTIFICATION_PERMISSION_PROMPTED = "notification_permission_prompted"
        const val NOTIFICATION_PERMISSION_REQUEST = 4101
    }
}
