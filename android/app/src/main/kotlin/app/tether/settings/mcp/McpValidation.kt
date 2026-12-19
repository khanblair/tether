package app.tether.settings.mcp

/** Longest server name, in characters. */
const val MCP_NAME_MAX = 40

/** Longest header name, in characters. */
const val MCP_HEADER_NAME_MAX = 64

/** Largest header value, in UTF-8 bytes (4 KiB). */
const val MCP_HEADER_VALUE_MAX_BYTES = 4096

/** Most headers one server can carry. */
const val MCP_MAX_HEADERS = 8

/** Most environment variables one server can carry. */
const val MCP_MAX_ENVIRONMENT_ENTRIES = 16

/** Most distinct `${NAME}` placeholders one address can carry. */
const val MCP_URL_SECRET_MAX = 8

/** Largest total stdio argument list, in UTF-8 bytes. */
const val MCP_ARGUMENTS_MAX_BYTES = 64 * 1024

/** Largest stdio environment value, in UTF-8 bytes. */
const val MCP_ENVIRONMENT_VALUE_MAX_BYTES = 4 * 1024

/** Longest tool description shown, in characters, counting the ellipsis. */
const val MCP_DESCRIPTION_MAX = 300

private const val HTTPS_PREFIX = "https://"
private const val ELLIPSIS = "…"

private val NAME_RULE = Regex("[a-z0-9][a-z0-9-]{0,${MCP_NAME_MAX - 1}}")
private val HEADER_NAME_RULE = Regex("[A-Za-z0-9-]{1,$MCP_HEADER_NAME_MAX}")
private val ENVIRONMENT_NAME_RULE = Regex("[A-Za-z_][A-Za-z0-9_]*")
private val PLACEHOLDER_RULE = Regex("\\$\\{([A-Za-z_][A-Za-z0-9_]{0,63})\\}")
private const val PLACEHOLDER_OPEN = "\${"

/**
 * Header names that the core or the transport sets itself. They are refused on every path.
 * Compared in lowercase.
 */
private val RESERVED_HEADER_NAMES =
    setOf(
        "host",
        "content-length",
        "transfer-encoding",
        "connection",
        "accept",
        "content-type",
        "mcp-session-id",
        "mcp-protocol-version",
    )

/**
 * True when [name] fits the core's rule: a lowercase letter or digit first, then lowercase letters,
 * digits, or hyphens, up to 40 characters.
 */
fun isValidServerName(name: String): Boolean = NAME_RULE.matches(name)

/**
 * True when [name] is a header name: letters, digits, or hyphens, up to 64 characters, and not a
 * reserved name such as Host or Content-Type (any case).
 */
fun isValidHeaderName(name: String): Boolean =
    HEADER_NAME_RULE.matches(name) && name.lowercase() !in RESERVED_HEADER_NAMES

/**
 * True when [value] can be sent as a header: not blank, at most 4 KiB in UTF-8, and no control
 * characters, so no line break can split the header.
 */
fun isValidHeaderValue(value: String): Boolean =
    value.isNotBlank() &&
        value.none { it.isISOControl() } &&
        value.toByteArray(Charsets.UTF_8).size <= MCP_HEADER_VALUE_MAX_BYTES

/** True when a stdio command is non-empty and contains no NUL byte. */
fun isValidStdioCommand(command: String): Boolean = command.isNotEmpty() && '\u0000' !in command

/** True when the total argument bytes are within the core's bound. */
fun isValidStdioArguments(arguments: String): Boolean =
    stdioArguments(arguments).sumOf { it.toByteArray(Charsets.UTF_8).size } <=
        MCP_ARGUMENTS_MAX_BYTES

/** Splits the form's one-argument-per-line text into core arguments. */
fun stdioArguments(arguments: String): List<String> =
    arguments
        .lineSequence()
        .map { it.removeSuffix("\r") }
        .filter(String::isNotEmpty)
        .toList()

/** True when a stdio environment name follows the shell variable rule. */
fun isValidEnvironmentName(name: String): Boolean = ENVIRONMENT_NAME_RULE.matches(name)

/** True when a stdio environment value fits the core's size bound. */
fun isValidEnvironmentValue(value: String): Boolean =
    value.toByteArray(Charsets.UTF_8).size <= MCP_ENVIRONMENT_VALUE_MAX_BYTES

/**
 * The distinct `${NAME}` placeholder names in [url], in order of first appearance. The names
 * do not include the `${` and `}` marks.
 */
fun urlSecretNames(url: String): List<String> =
    PLACEHOLDER_RULE
        .findAll(url)
        .map { it.groupValues[1] }
        .distinct()
        .toList()

/**
 * True when [url] is a valid address, where each `${NAME}` placeholder counts as `x`. The address
 * starts with https://, has a host, and carries no user name or password. A placeholder is
 * allowed only after the host, at most [MCP_URL_SECRET_MAX] distinct names, and no stray `${`.
 */
fun isValidServerUrl(url: String): Boolean {
    val filled = PLACEHOLDER_RULE.replace(url, "x")
    return urlSecretNames(url).size <= MCP_URL_SECRET_MAX &&
        PLACEHOLDER_OPEN !in hostOf(url) &&
        PLACEHOLDER_OPEN !in filled &&
        isPlainHttpsUrl(filled)
}

private fun isPlainHttpsUrl(url: String): Boolean {
    val printable = url.all { it.code > ' '.code && it.code <= '~'.code }
    val authority = hostOf(url)
    return url.startsWith(HTTPS_PREFIX) && printable && authority.isNotEmpty() && '@' !in authority
}

/** The host part of [url], without the scheme, path, query, or fragment. Empty if there is none. */
fun hostOf(url: String): String =
    url
        .removePrefix(HTTPS_PREFIX)
        .takeWhile { it != '/' && it != '?' && it != '#' }

/**
 * A tool description as plain text. Control characters other than a line break become spaces,
 * and text longer than [MCP_DESCRIPTION_MAX] is cut to that many characters, the last one an
 * ellipsis. A server controls this text, so nothing in it is ever read as markup.
 */
fun plainDescription(text: String): String {
    val clean = text.map { if (it.isISOControl() && it != '\n') ' ' else it }.joinToString("")
    if (clean.length <= MCP_DESCRIPTION_MAX) return clean
    return clean.take(MCP_DESCRIPTION_MAX - ELLIPSIS.length).trimEnd() + ELLIPSIS
}
