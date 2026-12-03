package app.tether.platform

import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import app.tether.MainActivity
import app.tether.R
import app.tether.core.generated.RunServicePlatform

/** Keeps an interactive agent turn alive while the screen is off. */
class AgentRunService : Service() {
    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (intent?.action == ACTION_STOP) {
            intent.getStringExtra(EXTRA_SESSION_ID)?.let(AgentSessionRegistry::stop)
            stopSelf()
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, notification(AgentSessionRegistry.notice()))
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun notification(notice: AgentSessionNotice?): Notification {
        val content =
            buildAgentRunNotificationContent(
                sessionTitle = notice?.title.orEmpty(),
                project = notice?.project.orEmpty(),
                progress = notice?.progress,
            )
        val title = content.title.ifBlank { getString(R.string.platform_run_title) }
        val text = content.text.ifBlank { getString(R.string.app_name) }
        return NotificationCompat
            .Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(openIntent(notice?.sessionId))
            .addAction(
                0,
                getString(R.string.platform_run_stop),
                stopIntent(notice?.sessionId),
            ).setOngoing(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .build()
    }

    private fun openIntent(sessionId: String?): PendingIntent =
        PendingIntent.getActivity(
            this,
            OPEN_REQUEST_CODE,
            Intent(this, MainActivity::class.java)
                .putExtra(EXTRA_SESSION_ID, sessionId)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun stopIntent(sessionId: String?): PendingIntent =
        PendingIntent.getService(
            this,
            STOP_REQUEST_CODE,
            Intent(this, AgentRunService::class.java)
                .setAction(ACTION_STOP)
                .putExtra(EXTRA_SESSION_ID, sessionId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    companion object {
        const val ACTION_STOP = "app.tether.platform.STOP_AGENT_RUN"
        const val ACTION_REFRESH = "app.tether.platform.REFRESH_AGENT_RUN"
        const val EXTRA_SESSION_ID = "agent_session_id"
        const val CHANNEL_ID = "agent_run"
        const val NOTIFICATION_ID = 7301
        private const val OPEN_REQUEST_CODE = 7302
        private const val STOP_REQUEST_CODE = 7303

        /** Starts the service in the form Android requires for the current API level. */
        fun start(context: Context) {
            val intent = Intent(context, AgentRunService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                ContextCompat.startForegroundService(context, intent)
            } else {
                context.startService(intent)
            }
        }

        /** Refreshes the ongoing notice after the core reports a new step. */
        fun refresh(context: Context) {
            context.startService(
                Intent(context, AgentRunService::class.java).setAction(ACTION_REFRESH),
            )
        }
    }
}

/** The core callback that starts and stops [AgentRunService]. */
class AgentRunServicePlatform(
    private val context: Context,
) : RunServicePlatform {
    private val tracker =
        AgentRunServiceTracker(
            object : AgentServiceController {
                override fun start() = AgentRunService.start(context)

                override fun stop() {
                    context.stopService(Intent(context, AgentRunService::class.java))
                }
            },
        )

    override fun startRunService() = tracker.start()

    override fun stopRunService() = tracker.stop()
}

/** Keeps one foreground service alive while one or more interactive turns are running. */
interface AgentServiceController {
    fun start()

    fun stop()
}

class AgentRunServiceTracker(
    private val controller: AgentServiceController,
) {
    private var running = 0

    @Synchronized
    fun start() {
        if (running++ == 0) controller.start()
    }

    @Synchronized
    fun stop() {
        if (running == 0) return
        if (--running == 0) controller.stop()
    }
}
