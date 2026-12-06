package app.tether.connectorplatform

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.IBinder
import androidx.core.content.ContextCompat
import app.tether.TetherApp
import app.tether.di.AppModule
import app.tether.di.connectorWiring
import app.tether.settings.connectors.ChatConnectorKind
import app.tether.settings.connectors.messageRes
import app.tether.settings.connectors.strings
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import java.util.concurrent.ConcurrentHashMap

/**
 * Keeps Tether listening for chat messages while the person has a connector on. It runs one poll
 * loop for each connector that is on, runs what the chats ask, and forwards approvals and results
 * from every session to every running connector. It is a foreground service with a quiet notice,
 * so Android keeps the process alive. Starting it again re-reads which connectors are on.
 */
class ConnectorService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val loops = ConcurrentHashMap<ChatConnectorKind, Job>()
    private val backends = ConcurrentHashMap<ChatConnectorKind, ConnectorBackend>()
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
        syncLoops()
        if (loops.isEmpty()) stopSelf()
        return if (loops.isEmpty()) START_NOT_STICKY else START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        ConnectorRelay.events = null
        events?.close()
        scope.cancel()
        app?.releaseAll()
        super.onDestroy()
    }

    /** Stops the loops of connectors switched off and starts the loops of those switched on. */
    private fun syncLoops() {
        val module = (application as TetherApp).module
        val plan = planLoops(ConnectorSwitch.enabled(this), loops.keys)
        plan.stop.forEach(::stopLoop)
        if (plan.start.isNotEmpty()) shareEvents(module)
        plan.start.forEach { startLoop(module, it) }
    }

    /** Builds the parts every connector shares: the app glue and the session event relay. */
    private fun shareEvents(module: AppModule) {
        if (events != null) return
        val glue =
            AppConnectorApp(module) {
                backends.values.sumOf(ConnectorBackend::pendingApprovalCount)
            }
        val queued =
            QueuedConnectorEvents(
                scope,
                FanOutAnnouncer({ backends.values }),
                AndroidConnectorTexts(this, ChatConnectorKind.Telegram),
                onTurnEnded = glue::release,
            )
        app = glue
        events = queued
        ConnectorRelay.events = queued
    }

    private fun startLoop(
        module: AppModule,
        kind: ChatConnectorKind,
    ) {
        val glue = app ?: return
        val backend = module.connectorWiring(kind).backend
        backends[kind] = backend
        val runner = ConnectorActionRunner(glue, backend, AndroidConnectorTexts(this, kind))
        loops[kind] =
            scope.launch {
                val stopped = ConnectorLoop(backend, runner::run).run()
                notices.stopped(
                    getString(kind.strings().title),
                    getString(stopped.failure.messageRes(kind)),
                )
                loops.remove(kind)
                backends.remove(kind)
                if (loops.isEmpty()) stopSelf()
            }
    }

    private fun stopLoop(kind: ChatConnectorKind) {
        loops.remove(kind)?.cancel()
        backends.remove(kind)
    }

    companion object {
        internal const val ACTION_START = "app.tether.connector.START"
        internal const val ACTION_STOP = "app.tether.connector.STOP"

        /** Starts the service, or tells a running one to re-read the switches. False if refused. */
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

        /** Makes the service match the switches: running when any connector is on, else stopped. */
        fun sync(context: Context) {
            if (ConnectorSwitch.enabled(context).isEmpty()) stop(context) else start(context)
        }
    }
}
