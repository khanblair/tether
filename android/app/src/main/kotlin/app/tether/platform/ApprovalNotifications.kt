package app.tether.platform

import android.app.Notification
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import app.tether.MainActivity
import app.tether.R
import app.tether.core.generated.NotifyPlatform
import java.util.concurrent.ConcurrentHashMap

private const val APPROVAL_CHANNEL_ID = "approvals"
private const val COLLAPSED_TARGET_LIMIT = 120
private const val NOTIFICATION_BASE = 7400
private const val ID_MASK = 0x3fff

/** Text variants for the collapsed and expanded approval notification. */
data class ApprovalNotificationContent(
    val title: String,
    val collapsed: String,
    val expanded: String,
)

/** Keeps the exact core target in the expanded notification while keeping the collapsed line
 * short.
 */
fun buildApprovalNotificationContent(
    tool: String,
    target: String,
    summary: String,
): ApprovalNotificationContent {
    val collapsedTarget = target.take(COLLAPSED_TARGET_LIMIT)
    val collapsed =
        if (target.length > COLLAPSED_TARGET_LIMIT) {
            "$collapsedTarget…"
        } else {
            collapsedTarget
        }
    val expanded = summary.takeIf(String::isNotBlank)?.let { "$it\n\n$target" } ?: target
    return ApprovalNotificationContent(tool, collapsed, expanded)
}

/**
 * The runtime permission for notices. A literal because the framework constant needs API 33;
 * `ContextCompat.checkSelfPermission` answers from the notification setting before that.
 */
private const val POST_NOTIFICATIONS = "android.permission.POST_NOTIFICATIONS"

/** Posts approval actions when the session is outside the visible app. */
class ApprovalNotificationPlatform(
    private val context: Context,
) : NotifyPlatform {
    private val notificationsBySession = ConcurrentHashMap<String, MutableSet<Int>>()
    private val finished = TurnFinishedNotices(context)

    override fun showApproval(
        sessionId: String,
        toolCallId: String,
        tool: String,
        target: String,
        summary: String,
    ) {
        if (!mayPostNotice(context)) return
        val id = notificationId(toolCallId)
        val content = buildApprovalNotificationContent(tool, target, summary)
        // The tool and its target can hold a command or a secret, so they show only when the phone
        // is unlocked. A locked phone shows the public version: no target, no buttons.
        val locked =
            NotificationCompat
                .Builder(context, APPROVAL_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(context.getString(R.string.platform_approval_needed))
                .setContentIntent(openIntent(sessionId))
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .build()
        val allow =
            NotificationCompat.Action
                .Builder(
                    0,
                    context.getString(R.string.platform_approval_allow),
                    answerIntent(ApprovalAction.ALLOW, sessionId, toolCallId),
                ).setAuthenticationRequired(true)
                .build()
        val notice =
            NotificationCompat
                .Builder(context, APPROVAL_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(content.title)
                .setContentText(content.collapsed)
                .setStyle(NotificationCompat.BigTextStyle().bigText(content.expanded))
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(locked)
                .setContentIntent(openIntent(sessionId))
                .addAction(allow)
                .addAction(
                    0,
                    context.getString(R.string.platform_approval_deny),
                    answerIntent(ApprovalAction.DENY, sessionId, toolCallId),
                ).addAction(
                    0,
                    context.getString(R.string.platform_approval_open),
                    openIntent(sessionId),
                ).setAutoCancel(true)
                .build()
        notificationsBySession.computeIfAbsent(sessionId) { ConcurrentHashMap.newKeySet() }.add(id)
        postIfAllowed(context, id, notice)
    }

    override fun showQuestion(
        sessionId: String,
        toolCallId: String,
        question: String,
        options: List<String>,
    ) = Unit

    /** Shows what a turn that ended in the background did, and opens the session on a tap. */
    override fun showTurnFinished(
        sessionId: String,
        title: String,
        ok: Boolean,
        message: String,
    ) = finished.show(sessionId, ok, message)

    override fun updateRunProgress(
        sessionId: String,
        step: String,
    ) {
        AgentSessionRegistry.updateProgress(sessionId, step)
        AgentRunService.refresh(context)
    }

    override fun clear(sessionId: String) {
        notificationsBySession.remove(sessionId)?.forEach { id ->
            NotificationManagerCompat.from(context).cancel(id)
        }
    }

    private fun answerIntent(
        action: ApprovalAction,
        sessionId: String,
        toolCallId: String,
    ): PendingIntent =
        PendingIntent.getBroadcast(
            context,
            notificationId(toolCallId) + action.ordinal,
            Intent(context, ApprovalActionReceiver::class.java)
                .setAction(action.action)
                .putExtra(EXTRA_SESSION_ID, sessionId)
                .putExtra(EXTRA_TOOL_CALL_ID, toolCallId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun openIntent(sessionId: String): PendingIntent =
        PendingIntent.getActivity(
            context,
            notificationId(sessionId),
            Intent(context, MainActivity::class.java)
                .putExtra(AgentRunService.EXTRA_SESSION_ID, sessionId)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun notificationId(key: String): Int = NOTIFICATION_BASE + (key.hashCode() and ID_MASK)
}

private fun canPostNotifications(context: Context): Boolean =
    !AgentSessionRegistry.isAppForeground() &&
        NotificationManagerCompat.from(context).areNotificationsEnabled()

/** True when a notice may show now: the app is in the background and the user allows notices. */
internal fun mayPostNotice(context: Context): Boolean =
    canPostNotifications(context) &&
        ContextCompat.checkSelfPermission(context, POST_NOTIFICATIONS) ==
        PackageManager.PERMISSION_GRANTED

/** Posts [notice] when the notification permission is granted. The check sits here, beside the
 * call, so lint can see it.
 */
internal fun postIfAllowed(
    context: Context,
    id: Int,
    notice: Notification,
) {
    if (ContextCompat.checkSelfPermission(context, POST_NOTIFICATIONS) !=
        PackageManager.PERMISSION_GRANTED
    ) {
        return
    }
    NotificationManagerCompat.from(context).notify(id, notice)
}

/** Answers an approval from a lock-screen action through the same open-session registry as the
 * UI.
 */
class ApprovalActionReceiver : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val sessionId = intent.getStringExtra(EXTRA_SESSION_ID) ?: return
        val toolCallId = intent.getStringExtra(EXTRA_TOOL_CALL_ID) ?: return
        val answered = routeApproval(intent.action, sessionId, toolCallId)
        if (answered) {
            NotificationManagerCompat.from(context).cancel(
                NOTIFICATION_BASE + (toolCallId.hashCode() and ID_MASK),
            )
        }
    }
}

/** Routes both notification actions through the same registry as the in-app approval bar. */
internal fun routeApproval(
    action: String?,
    sessionId: String,
    toolCallId: String,
): Boolean =
    when (action) {
        ApprovalAction.ALLOW.action -> AgentSessionRegistry.approve(sessionId, toolCallId)
        ApprovalAction.DENY.action -> AgentSessionRegistry.deny(sessionId, toolCallId)
        else -> false
    }

private enum class ApprovalAction(
    val action: String,
) {
    ALLOW("app.tether.platform.ALLOW_APPROVAL"),
    DENY("app.tether.platform.DENY_APPROVAL"),
}

private const val EXTRA_SESSION_ID = "approval_session_id"
private const val EXTRA_TOOL_CALL_ID = "approval_tool_call_id"

/** Lets the receiver tests avoid constructing a full Android notification. */
internal fun approvalActionExtras(
    sessionId: String,
    toolCallId: String,
): Bundle =
    Bundle().apply {
        putString(EXTRA_SESSION_ID, sessionId)
        putString(EXTRA_TOOL_CALL_ID, toolCallId)
    }
