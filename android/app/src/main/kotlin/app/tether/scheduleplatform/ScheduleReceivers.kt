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
        val taskId = dueTaskId(intent) ?: return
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

    /** The task named by a due alarm, or null for any other intent. */
    private fun dueTaskId(intent: Intent): String? =
        if (intent.action == ACTION_SCHEDULE_DUE) intent.getStringExtra(EXTRA_TASK_ID) else null

    /** Claims the due run and marks it blocked, unless it was missed. */
    private fun markBlocked(
        app: TetherApp,
        taskId: String,
    ) {
        val runtime = app.module.scheduleGateway.runtime
        val run = runtime.claimDue(taskId, System.currentTimeMillis())
        if (run.status != "missed") {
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
        if (intent.action !in SYSTEM_ACTIONS) return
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

private val SYSTEM_ACTIONS =
    setOf(
        Intent.ACTION_BOOT_COMPLETED,
        Intent.ACTION_TIMEZONE_CHANGED,
        Intent.ACTION_TIME_CHANGED,
    )
