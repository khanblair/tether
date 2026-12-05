package app.tether.session.context

import app.tether.core.generated.ContextBreakdownView
import app.tether.core.generated.SessionRuntime

/** One part of the context: a prompt section, the tools, attached files, or one role's messages. */
data class ContextPart(
    val name: String,
    val approxTokens: Long,
)

/**
 * The context of one session. [window] is the model's context size, or null when the catalog does
 * not report it. [percent] is set only when [window] is set. [parts] are in the order the core
 * lists them.
 */
data class ContextReport(
    val window: Long?,
    val usedTokens: Long,
    val percent: Int?,
    val parts: List<ContextPart>,
)

/** The app boundary for the context breakdown of a session. */
interface ContextGateway {
    /** The context breakdown of [sessionId]. The call blocks, so run it off the main thread. */
    fun breakdown(sessionId: String): ContextReport
}

/**
 * The real gateway over the session runtime. The runtime opens on the first call, which runs off
 * the main thread.
 */
class CoreContextGateway(
    private val runtime: Lazy<SessionRuntime>,
) : ContextGateway {
    override fun breakdown(sessionId: String): ContextReport =
        runtime.value.contextBreakdown(sessionId).toReport()
}

private fun ContextBreakdownView.toReport(): ContextReport =
    ContextReport(
        window = window?.toLong(),
        usedTokens = usedTokens.toLong(),
        percent = percent?.toInt(),
        parts =
            sections.map { section ->
                ContextPart(name = section.name, approxTokens = section.approxTokens.toLong())
            },
    )
