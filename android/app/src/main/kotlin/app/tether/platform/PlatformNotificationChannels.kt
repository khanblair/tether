package app.tether.platform

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Build
import app.tether.R

/** Creates the channels owned by the platform package. */
fun createPlatformNotificationChannels(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val manager = context.getSystemService(NotificationManager::class.java) ?: return
    manager.createNotificationChannel(
        NotificationChannel(
            AgentRunService.CHANNEL_ID,
            context.getString(R.string.platform_run_channel_name),
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = context.getString(R.string.platform_run_channel_description)
        },
    )
}
