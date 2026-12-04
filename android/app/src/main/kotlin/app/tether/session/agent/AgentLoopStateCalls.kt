package app.tether.session.agent

/** Changes the status of one tracked tool call. */
internal fun AgentLoopState.setCallStatus(
    toolCallId: String,
    status: ToolStatus,
): AgentLoopState =
    copy(calls = calls.map { if (it.id == toolCallId) it.copy(status = status) else it })

/** Records the exit code and duration of one tracked tool call. */
internal fun AgentLoopState.setCallFooter(
    toolCallId: String,
    exitCode: Int?,
    durationMs: Long?,
): AgentLoopState =
    copy(
        calls =
            calls.map {
                if (it.id == toolCallId) {
                    it.copy(exitCode = exitCode, durationMs = durationMs)
                } else {
                    it
                }
            },
    )
