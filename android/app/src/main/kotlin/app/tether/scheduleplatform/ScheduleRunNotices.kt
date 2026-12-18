package app.tether.scheduleplatform

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import app.tether.MainActivity
import app.tether.R
import app.tether.platform.PrefsRunGlimpseSetting
import app.tether.platform.RunGlimpseSetting
import app.tether.platform.glimpseLine
import app.tether.platform.glimpseText

/** The notices a scheduled run shows: the running notice with Stop, and the result notice. */
internal class ScheduleRunNotices(
    private val context: Context,
    private val glimpseSetting: RunGlimpseSetting = PrefsRunGlimpseSetting(context),
) {
    fun notifyRunning(
        taskId: String,
        title: String,
    ) {
        context
            .getSystemService(NotificationManager::class.java)
            ?.notify(notificationId(taskId), running(taskId, title))
    }

    fun finished(result: RunResult) {
        val outcome = context.getString(finishedTitleRes(result.success, result.awaitingApproval))
        val shown = result.withGlimpse(glimpseSetting.enabled())
        val content = runResultContent(shown.taskTitle, outcome, shown.reply, shown.reason)
        // The lock screen shows only the outcome. The task name and what was done wait for the
        // unlock, because the reply can hold private text.
        val locked =
            NotificationCompat
                .Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(outcome)
                .setContentIntent(openIntent(result))
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .build()
        val builder =
            NotificationCompat
                .Builder(context, CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(content.title)
                .setSubText(content.subText)
                .setContentText(content.collapsed)
                .setStyle(NotificationCompat.BigTextStyle().bigText(content.expanded))
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(locked)
                .setContentIntent(openIntent(result))
                .setAutoCancel(true)
        if (result.sessionId != null) {
            builder.addAction(
                0,
                context.getString(R.string.scheduled_details_action),
                taskIntent(result.taskId),
            )
        }
        runCatching {
            context
                .getSystemService(NotificationManager::class.java)
                ?.notify(resultNotificationId(result.taskId), builder.build())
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
            .setContentIntent(taskIntent(taskId))
            .addAction(0, context.getString(R.string.scheduled_stop_action), stopIntent(taskId))
            .setOngoing(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()

    /** A tap on a result opens the session that did the work, or the task when there is none. */
    private fun openIntent(result: RunResult): PendingIntent =
        if (result.sessionId == null) {
            taskIntent(result.taskId)
        } else {
            PendingIntent.getActivity(
                context,
                resultNotificationId(result.taskId),
                Intent(context, MainActivity::class.java)
                    .putExtra("schedule_task_id", result.taskId)
                    .putExtra("schedule_session_id", result.sessionId)
                    .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

    /** Opens the task: its settings and its run history. */
    private fun taskIntent(taskId: String): PendingIntent =
        PendingIntent.getActivity(
            context,
            notificationId(taskId),
            Intent(context, MainActivity::class.java)
                .putExtra("schedule_task_id", taskId)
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

/**
 * How a scheduled run ended, for its result notice. [reply] is the text of the last assistant
 * message, which says what was done. [reason] is why a run did not finish, such as a failure or a
 * blocked start. [sessionId] is the session the run used, when it got that far.
 */
internal data class RunResult(
    val taskId: String,
    val taskTitle: String? = null,
    val success: Boolean,
    val awaitingApproval: Boolean = false,
    val sessionId: String? = null,
    val reply: String = "",
    val reason: String? = null,
)

/** The words of a result notice. */
internal data class RunResultContent(
    val title: String,
    val subText: String?,
    val collapsed: String?,
    val expanded: String?,
)

/**
 * The words of a result notice. The task name is the title and the outcome is the sub text, so the
 * notice reads "Daily summary" and "Scheduled task finished". The glimpse comes from the last
 * reply, or from the [reason] when the run did not finish. With neither, only the outcome shows.
 */
internal fun runResultContent(
    taskTitle: String?,
    outcome: String,
    reply: String,
    reason: String?,
): RunResultContent {
    val source = reply.ifBlank { reason.orEmpty() }
    val line = glimpseLine(source).ifBlank { null }
    val text = glimpseText(source).ifBlank { null }
    return if (taskTitle.isNullOrBlank()) {
        RunResultContent(outcome, null, line, text)
    } else {
        RunResultContent(taskTitle, outcome, line, text)
    }
}

/**
 * The result a notice may show. With the glimpse off, the notice names the task and the outcome
 * and shows no result text.
 */
internal fun RunResult.withGlimpse(enabled: Boolean): RunResult =
    if (enabled) this else copy(reply = "", reason = null)
