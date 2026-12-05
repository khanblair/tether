package app.tether.scheduleplatform

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import app.tether.MainActivity
import app.tether.R

/** The notices a scheduled run shows: the running notice with Stop, and the result notice. */
internal class ScheduleRunNotices(
    private val context: Context,
) {
    fun notifyRunning(
        taskId: String,
        title: String,
    ) {
        context
            .getSystemService(NotificationManager::class.java)
            ?.notify(notificationId(taskId), running(taskId, title))
    }

    fun finished(
        taskId: String,
        success: Boolean,
        approvalSessionId: String? = null,
    ) {
        val title =
            context.getString(
                finishedTitleRes(success, awaitingApproval = approvalSessionId != null),
            )
        val notice =
            NotificationCompat
                .Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(title)
                .setContentText(
                    approvalSessionId?.let { context.getString(R.string.scheduled_approval_body) },
                ).setContentIntent(openTaskIntent(taskId, approvalSessionId))
                .setAutoCancel(true)
                .build()
        runCatching {
            context
                .getSystemService(NotificationManager::class.java)
                ?.notify(resultNotificationId(taskId), notice)
        }
    }

    fun running(
        taskId: String,
        title: String?,
    ): Notification =
        NotificationCompat
            .Builder(context, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_launcher_monochrome)
            .setContentTitle(context.getString(R.string.scheduled_running_title))
            .setContentText(title?.let { context.getString(R.string.scheduled_running_body, it) })
            .setContentIntent(openTaskIntent(taskId))
            .addAction(0, context.getString(R.string.scheduled_stop_action), stopIntent(taskId))
            .setOngoing(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()

    private fun openTaskIntent(
        taskId: String,
        sessionId: String? = null,
    ): PendingIntent =
        PendingIntent.getActivity(
            context,
            notificationId(taskId),
            Intent(context, MainActivity::class.java)
                .putExtra("schedule_task_id", taskId)
                .putExtra("schedule_session_id", sessionId)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun stopIntent(taskId: String): PendingIntent =
        PendingIntent.getService(
            context,
            notificationId(taskId),
            Intent(context, ScheduleRunService::class.java)
                .setAction(ScheduleRunService.ACTION_STOP)
                .putExtra(EXTRA_TASK_ID, taskId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    companion object {
        private const val CHANNEL_ID = "scheduled_tasks"
        private const val NOTIFICATION_BASE = 7200
        private const val RESULT_NOTIFICATION_BASE = 30000
        private const val ID_MASK = 0x3fff

        fun notificationId(taskId: String): Int =
            NOTIFICATION_BASE + (taskId.hashCode() and ID_MASK)

        internal fun resultNotificationId(taskId: String): Int =
            RESULT_NOTIFICATION_BASE + (taskId.hashCode() and ID_MASK)
    }
}

/**
 * The title for a finished run. An approval wait wins over success, and anything that did not
 * succeed, including a paused run, uses the attention title.
 */
internal fun finishedTitleRes(
    success: Boolean,
    awaitingApproval: Boolean,
): Int =
    when {
        awaitingApproval -> R.string.scheduled_approval_title
        success -> R.string.scheduled_finished_title
        else -> R.string.scheduled_failed_title
    }
