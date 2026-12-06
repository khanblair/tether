package app.tether.connectorplatform

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import app.tether.MainActivity
import app.tether.R

/** The notices of the connector service: the ongoing one, and the one shown when it stops. */
internal class ConnectorNotices(
    private val context: Context,
) {
    /** The ongoing, low-importance notice. */
    fun running(): Notification =
        NotificationCompat
            .Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(context.getString(R.string.connector_service_title))
            .setContentText(context.getString(R.string.connector_service_body))
            .setContentIntent(openIntent())
            .setOngoing(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()

    /** Tells the person polling of [connector] stopped, with the reason. */
    fun stopped(
        connector: String,
        reason: String,
    ) {
        val notice =
            NotificationCompat
                .Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(
                    context.getString(R.string.connector_service_stopped_title, connector),
                ).setContentText(reason)
                .setContentIntent(openIntent())
                .setAutoCancel(true)
                .build()
        runCatching {
            context
                .getSystemService(NotificationManager::class.java)
                ?.notify(connector, STOPPED_ID, notice)
        }
    }

    private fun openIntent(): PendingIntent =
        PendingIntent.getActivity(
            context,
            RUNNING_ID,
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    companion object {
        const val CHANNEL_ID = "chat_connectors"
        const val RUNNING_ID = 7600
        private const val STOPPED_ID = 7601
    }
}
