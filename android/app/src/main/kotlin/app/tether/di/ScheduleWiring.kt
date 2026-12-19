package app.tether.di

import android.content.Context
import android.content.Intent
import android.net.Uri
import app.tether.isInternalOpen
import app.tether.scheduleplatform.CoreScheduleGateway
import app.tether.scheduleplatform.ScheduleDependencies
import app.tether.scheduleplatform.SchedulePlatform

/** Builds the scheduled-task gateway. Its store folder lives under the app's files directory. */
internal fun createScheduleGateway(
    context: Context,
    deps: ScheduleDependencies,
): CoreScheduleGateway =
    CoreScheduleGateway(
        SchedulePlatform(context, context.filesDir.resolve("schedules").absolutePath),
        deps,
    )

/**
 * The app route a notification opens: a session when the intent names one, otherwise a task.
 * Null when the intent names neither, or when it did not come through the app's own alias:
 * [app.tether.MainActivity] is exported, so any app can send it these extras.
 */
internal fun scheduleRouteFor(intent: Intent?): String? {
    if (!isInternalOpen(intent?.component?.className)) return null
    val sessionId = intent?.getStringExtra("schedule_session_id")
    val taskId = intent?.getStringExtra("schedule_task_id")
    val agentSessionId = intent?.getStringExtra("agent_session_id")
    return when {
        agentSessionId != null -> "session/${Uri.encode(agentSessionId)}"
        sessionId != null -> "session/${Uri.encode(sessionId)}"
        taskId != null -> "schedules/${Uri.encode(taskId)}"
        else -> null
    }
}
