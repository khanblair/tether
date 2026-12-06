package app.tether.connectorplatform

/**
 * Sends each announcement to every running connector. One that fails does not stop the others,
 * and [onFailure] hears about it. [targets] is read at each call, so a connector that starts or
 * stops later is included or left out at once.
 */
internal class FanOutAnnouncer(
    private val targets: () -> Collection<ConnectorAnnouncer>,
    private val onFailure: (Exception) -> Unit = {},
) : ConnectorAnnouncer {
    override fun announceApproval(
        sessionTitle: String,
        tool: String,
        target: String,
        sessionId: String,
        toolCallId: String,
    ) = each { it.announceApproval(sessionTitle, tool, target, sessionId, toolCallId) }

    override fun announceResult(
        sessionTitle: String,
        status: String,
        lastReply: String,
    ) = each { it.announceResult(sessionTitle, status, lastReply) }

    override fun answeredInApp(
        sessionId: String,
        toolCallId: String,
        approved: Boolean,
    ) = each { it.answeredInApp(sessionId, toolCallId, approved) }

    override fun expireSessionApprovals(sessionId: String) =
        each { it.expireSessionApprovals(sessionId) }

    @Suppress("TooGenericExceptionCaught")
    private fun each(action: (ConnectorAnnouncer) -> Unit) {
        for (target in targets()) {
            try {
                action(target)
            } catch (error: Exception) {
                onFailure(error)
            }
        }
    }
}
