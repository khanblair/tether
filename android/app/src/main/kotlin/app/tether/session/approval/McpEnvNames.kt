package app.tether.session.approval

/** The text the core puts after each environment name of a server command. */
private const val SECRET_MARK = "=<secret>"

/**
 * The environment names that a call of [tool] needs values for. The core shows an `mcp_add_server`
 * call with a local command as `NAME=<secret> ... command args`, one `NAME=<secret>` token per
 * name, before the command. A call of any other tool, or a call with no names, returns an empty
 * list. The agent never sends a value, so the person types each one on the approval card.
 */
internal fun mcpEnvNames(
    tool: String,
    target: String,
): List<String> =
    if (tool == MCP_ADD_TOOL) {
        target
            .split(' ')
            .takeWhile { it.endsWith(SECRET_MARK) }
            .map { it.removeSuffix(SECRET_MARK) }
            .filter { it.matches(ENV_NAME) }
    } else {
        emptyList()
    }

private val ENV_NAME = Regex("[A-Za-z_][A-Za-z0-9_]*")
