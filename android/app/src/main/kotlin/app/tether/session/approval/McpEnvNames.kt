package app.tether.session.approval

/** The text the core puts after each environment name of a server command. */
private const val SECRET_MARK = "=<secret>"

/** The start of a slot line in the multi-line target of an http add or an update. */
private const val SLOT_PREFIX = "secret "

/** The text between a slot's name and its detail on a slot line. */
private const val SLOT_SEPARATOR = " | "

/** The detail of a slot that the old single-line command format names. */
internal const val ENVIRONMENT_DETAIL = "environment variable"

/** A value the person must type for a call of an MCP tool. [detail] says where it goes. */
internal data class McpSecretSlot(
    val name: String,
    val detail: String,
)

/**
 * The secret slots that a call of [tool] needs values for. For `mcp_add_server` and
 * `mcp_update_server`, each line of the target that starts with `secret ` and holds a
 * ` | ` separator is one slot: the name before the separator and the detail after it. A name
 * must match [SLOT_NAME]. Duplicate names are dropped, and the order of the lines is kept.
 *
 * When an `mcp_add_server` target has no slot line, the old single-line format applies: each
 * leading `NAME=<secret>` token before the command is one slot with the detail
 * [ENVIRONMENT_DETAIL]. Any other tool, or a call with no slots, returns an empty list. The
 * agent never sends a value, so the person types each one on the approval card.
 */
internal fun mcpSecretSlots(
    tool: String,
    target: String,
): List<McpSecretSlot> {
    if (tool != MCP_ADD_TOOL && tool != MCP_UPDATE_TOOL) return emptyList()
    val lines =
        target
            .split('\n')
            .mapNotNull { slotFromLine(it) }
            .distinctBy { it.name }
    return when {
        lines.isNotEmpty() -> lines
        tool == MCP_ADD_TOOL -> tokenSlots(target)
        else -> emptyList()
    }
}

/** The names of [mcpSecretSlots], in the same order. */
internal fun mcpEnvNames(
    tool: String,
    target: String,
): List<String> = mcpSecretSlots(tool, target).map { it.name }

/**
 * The host of the first `http://` or `https://` address in the first line of [target], in lower
 * case. It ends at the first `/`, `?`, `#`, or `:`. Returns null when the line has no address.
 */
internal fun mcpTargetHost(target: String): String? {
    val firstLine = target.substringBefore('\n')
    val start = URL_SCHEME.find(firstLine)?.range?.last ?: return null
    val host = firstLine.substring(start + 1).takeWhile { it !in HOST_END }
    return host.lowercase().ifEmpty { null }
}

private fun slotFromLine(line: String): McpSecretSlot? {
    val body = line.removePrefix(SLOT_PREFIX)
    val name = body.substringBefore(SLOT_SEPARATOR)
    val isSlot =
        line.startsWith(SLOT_PREFIX) && body.contains(SLOT_SEPARATOR) && name.matches(SLOT_NAME)
    return if (isSlot) {
        McpSecretSlot(name = name, detail = body.substringAfter(SLOT_SEPARATOR))
    } else {
        null
    }
}

private fun tokenSlots(target: String): List<McpSecretSlot> =
    target
        .split(' ')
        .takeWhile { it.endsWith(SECRET_MARK) }
        .map { it.removeSuffix(SECRET_MARK) }
        .filter { it.matches(ENV_NAME) }
        .distinct()
        .map { McpSecretSlot(name = it, detail = ENVIRONMENT_DETAIL) }

/** A header name or an environment name of a slot line, such as `X-API-Key`. */
private val SLOT_NAME = Regex("[A-Za-z0-9_-]{1,128}")

/** An environment variable name of the old single-line format. */
private val ENV_NAME = Regex("[A-Za-z_][A-Za-z0-9_]*")

private val URL_SCHEME = Regex("https?://", RegexOption.IGNORE_CASE)

private const val HOST_END = "/?#:"
