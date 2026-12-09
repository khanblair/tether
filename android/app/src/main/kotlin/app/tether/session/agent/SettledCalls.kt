package app.tether.session.agent

/**
 * The live calls of a finished turn that the saved transcript already holds. Their cards belong
 * in the message that saved them, so the reply reads after its tool cards, as it does when the
 * session is reopened. While the turn runs or an approval waits, every live call stays in the live
 * section. A settled call keeps the target, exit code, and duration it showed live, which a saved
 * call does not carry.
 */
fun settledCalls(
    live: List<ToolCallUi>,
    saved: Map<String, ToolCallUi>,
    turnOpen: Boolean,
): Map<String, ToolCallUi> =
    if (turnOpen) {
        emptyMap()
    } else {
        live
            .mapNotNull { call ->
                saved[call.id]?.let { stored ->
                    call.id to
                        stored.copy(
                            target = call.target.ifBlank { stored.target },
                            exitCode = call.exitCode,
                            durationMs = call.durationMs,
                        )
                }
            }.toMap()
    }
