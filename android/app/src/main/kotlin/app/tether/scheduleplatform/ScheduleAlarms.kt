package app.tether.scheduleplatform

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.net.toUri
import app.tether.schedules.ScheduleTask

/** Sets one inexact idle-capable alarm for each enabled task's next local occurrence. */
class ScheduleAlarms(
    private val context: Context,
) {
    private val manager = context.getSystemService(AlarmManager::class.java)

    fun sync(tasks: List<ScheduleTask>) {
        tasks.forEach(::update)
    }

    fun update(task: ScheduleTask) {
        cancel(task.id)
        if (!task.enabled || task.nextRunAtMillis == null) return
        manager.setAndAllowWhileIdle(
            AlarmManager.RTC_WAKEUP,
            task.nextRunAtMillis.coerceAtLeast(System.currentTimeMillis() + MIN_DELAY_MS),
            pendingIntent(task.id),
        )
    }

    fun cancel(taskId: String) {
        manager.cancel(pendingIntent(taskId))
    }

    private fun pendingIntent(taskId: String): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            0,
            Intent(context, ScheduleAlarmReceiver::class.java).apply {
                action = ACTION_SCHEDULE_DUE
                data = "tether-schedule://task/${Uri.encode(taskId)}".toUri()
                putExtra(EXTRA_TASK_ID, taskId)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
}

internal const val ACTION_SCHEDULE_DUE = "app.tether.action.SCHEDULE_DUE"
internal const val EXTRA_TASK_ID = "task_id"
private const val MIN_DELAY_MS = 1_000L
