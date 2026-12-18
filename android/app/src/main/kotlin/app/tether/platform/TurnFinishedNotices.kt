package app.tether.platform

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import app.tether.MainActivity
import app.tether.R
import java.util.concurrent.Executors

private const val FINISHED_CHANNEL_ID = "finished_turns"
private const val NOTICE_BASE = 50000
private const val ID_MASK = 0x3fff

/** The words of a finished-turn notice: the title, the collapsed line, and the expanded text. */
internal data class TurnNoticeContent(
    val title: String,
    val collapsed: String,
    val expanded: String,
)

/**
 * The text of a finished-turn notification. [text] is the reply of a turn that finished, or the
 * error of one that failed. It shows as a short glimpse, so the person sees what was done without
 * opening the app. [fallback] stands in when the text holds no prose, such as a reply that is only
 * code. A blank [sessionTitle] falls back to [untitled].
 */
internal fun turnNoticeContent(
    sessionTitle: String,
    untitled: String,
    text: String,
    fallback: String,
): TurnNoticeContent {
    val line = glimpseLine(text).ifBlank { fallback }
    val expanded = glimpseText(text).ifBlank { fallback }
    return TurnNoticeContent(sessionTitle.ifBlank { untitled }, line, expanded)
}

/**
 * Posts a notice when a turn ends while Tether is in the background, whether the person is coding
 * in another app or the screen is off. The notice shows a glimpse of the reply (or the error), and
 * a tap opens the session. The lock screen shows only that a turn finished. The core calls this
 * only when the app is in the background and never for a stopped turn.
 */
internal class TurnFinishedNotices(
    private val context: Context,
    private val glimpseSetting: RunGlimpseSetting = PrefsRunGlimpseSetting(context),
) {
    // The core calls from its event thread, and the reply is read through the core, so the read
    // and the post happen on this thread instead.
    private val worker =
        Executors.newSingleThreadExecutor {
            Thread(it, "turn-notices").apply {
                isDaemon =
                    true
            }
        }

    fun show(
        sessionId: String,
        ok: Boolean,
        message: String,
    ) {
        if (!mayPostNotice(context)) return
        worker.execute { runCatching { post(sessionId, ok, message) } }
    }

    private fun post(
        sessionId: String,
        ok: Boolean,
        message: String,
    ) {
        if (!mayPostNotice(context)) return
        val glimpse = AgentSessionRegistry.glimpse(sessionId)
        val content =
            turnNoticeContent(
                sessionTitle = glimpse?.title.orEmpty(),
                untitled = context.getString(R.string.platform_turn_untitled),
                text =
                    noticeResultText(
                        enabled = glimpseSetting.enabled(),
                        ok = ok,
                        reply = glimpse?.lastReply.orEmpty(),
                        message = message,
                    ),
                fallback = context.getString(R.string.platform_turn_open_to_see),
            )
        val kind =
            context.getString(
                if (ok) R.string.platform_turn_done else R.string.platform_turn_failed,
            )
        val locked =
            NotificationCompat
                .Builder(context, FINISHED_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(kind)
                .setContentIntent(openIntent(sessionId))
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .build()
        val notice =
            NotificationCompat
                .Builder(context, FINISHED_CHANNEL_ID)
                .setSmallIcon(R.drawable.ic_launcher_monochrome)
                .setContentTitle(content.title)
                .setSubText(kind)
                .setContentText(content.collapsed)
                .setStyle(NotificationCompat.BigTextStyle().bigText(content.expanded))
                .setCategory(NotificationCompat.CATEGORY_STATUS)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(locked)
                .setContentIntent(openIntent(sessionId))
                .setAutoCancel(true)
                .build()
        postIfAllowed(context, noticeId(sessionId), notice)
    }

    private fun openIntent(sessionId: String): PendingIntent =
        PendingIntent.getActivity(
            context,
            noticeId(sessionId),
            Intent(context, MainActivity::class.java)
                .putExtra(AgentRunService.EXTRA_SESSION_ID, sessionId)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

    private fun noticeId(sessionId: String): Int = turnNoticeId(sessionId)
}

/** One notice per session: a newer result replaces the older one. */
internal fun turnNoticeId(sessionId: String): Int = NOTICE_BASE + (sessionId.hashCode() and ID_MASK)

/** Removes the finished-turn notice of a session, for when the person opens that session. */
internal fun clearTurnNotice(
    context: Context,
    sessionId: String,
) {
    NotificationManagerCompat.from(context).cancel(turnNoticeId(sessionId))
}
