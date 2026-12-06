package app.tether.connectorplatform

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.content.ContextCompat
import app.tether.R
import app.tether.TetherApp
import app.tether.settings.connectors.ConnectorFailure
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Keeps Tether listening for chat messages while the person has the connector on. It runs the poll
 * loop, runs what the chats ask, and forwards approvals and results from every session. It is a
 * foreground service with a quiet notice, so Android keeps the process alive.
 */
class ConnectorService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var loop: Job? = null
    private var events: QueuedConnectorEvents? = null
    private var app: AppConnectorApp? = null
    private lateinit var notices: ConnectorNotices

    override fun onCreate() {
        super.onCreate()
        notices = ConnectorNotices(this)
    }

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (intent?.action == ACTION_STOP) {
            stopSelf()
            return START_NOT_STICKY
        }
        startForeground(ConnectorNotices.RUNNING_ID, notices.running())
        if (loop == null) startLoop()
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        ConnectorRelay.events = null
        events?.close()
        scope.cancel()
        app?.releaseAll()
        super.onDestroy()
    }

    private fun startLoop() {
        val module = (application as TetherApp).module
        val backend = module.connectors.backend
        val texts = AndroidConnectorTexts(this)
        val appGlue = AppConnectorApp(this, module, backend::pendingApprovalCount)
        val queued =
            QueuedConnectorEvents(scope, backend, texts, onTurnEnded = appGlue::release)
        app = appGlue
        events = queued
        ConnectorRelay.events = queued
        val runner = ConnectorActionRunner(appGlue, backend, texts)
        loop =
            scope.launch {
                val stopped = ConnectorLoop(backend, runner::run).run()
                notices.stopped(stopped.failure.sentence(this@ConnectorService))
                stopSelf()
            }
    }

    companion object {
        internal const val ACTION_START = "app.tether.connector.START"
        internal const val ACTION_STOP = "app.tether.connector.STOP"

        /** Starts the service. Returns false when Android refuses a background launch. */
        fun start(context: Context): Boolean =
            try {
                ContextCompat.startForegroundService(
                    context,
                    Intent(context, ConnectorService::class.java).setAction(ACTION_START),
                )
                true
            } catch (_: RuntimeException) {
                false
            }

        /** Stops the service. */
        fun stop(context: Context) {
            context.stopService(Intent(context, ConnectorService::class.java))
        }
    }
}

/** The sentence for a failure that stopped polling. */
internal fun ConnectorFailure.sentence(context: Context): String =
    context.getString(
        when (this) {
            ConnectorFailure.BadToken -> R.string.connectors_error_bad_token
            ConnectorFailure.Offline -> R.string.connectors_error_offline
            ConnectorFailure.Conflict -> R.string.connectors_error_conflict
            ConnectorFailure.Busy -> R.string.connectors_error_busy
            ConnectorFailure.Unknown -> R.string.connectors_error_unknown
        },
    )
