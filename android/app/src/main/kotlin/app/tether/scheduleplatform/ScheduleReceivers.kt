package app.tether.scheduleplatform

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.tether.TetherApp

/** The OS delivers an enabled task's next occurrence, including while the app is closed. */
class ScheduleAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val taskId = dueTaskId(intent.action, intent.getStringExtra(EXTRA_TASK_ID)) ?: return
        if (ScheduleRunService.start(context, taskId)) return
        val pending = goAsync()
        val app = context.applicationContext as TetherApp
        app.module.launchInBackground {
            try {
                markBlocked(app, taskId)
                app.module.scheduleGateway.rescheduleAll()
            } catch (_: Exception) {
                // The task remains due in the durable store for recovery on the next app start.
            } finally {
                pending.finish()
            }
        }
    }

    /** Claims the due run and marks it blocked, unless it was missed. */
    private fun markBlocked(
        app: TetherApp,
        taskId: String,
    ) {
        val runtime = app.module.scheduleGateway.runtime
        val run = runtime.claimDue(taskId, System.currentTimeMillis())
        if (!isMissedRun(run.status)) {
            runtime.finishRun(
                run.id,
                "blocked",
                "Android could not start the scheduled run",
                null,
                System.currentTimeMillis(),
            )
        }
    }
}

/** Re-registers alarms after reboot or changes to the system clock or time zone. */
class ScheduleSystemReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        if (!isRescheduleAction(intent.action)) return
        val pending = goAsync()
        val app = context.applicationContext as TetherApp
        app.module.launchInBackground {
            try {
                app.module.scheduleGateway.rescheduleAll()
            } finally {
                pending.finish()
            }
        }
    }
}

private val RESCHEDULE_ACTIONS =
    setOf(
        Intent.ACTION_BOOT_COMPLETED,
        Intent.ACTION_TIMEZONE_CHANGED,
        Intent.ACTION_TIME_CHANGED,
    )

/** True for the system broadcasts that require every alarm to be registered again. */
internal fun isRescheduleAction(action: String?): Boolean =
    action != null && action in RESCHEDULE_ACTIONS

/** The task named by a due alarm, or null for any other intent. */
internal fun dueTaskId(
    action: String?,
    taskId: String?,
): String? = if (action == ACTION_SCHEDULE_DUE) taskId else null
