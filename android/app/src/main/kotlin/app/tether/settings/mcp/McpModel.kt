package app.tether.settings.mcp

import androidx.annotation.StringRes
import app.tether.R
import app.tether.core.generated.McpRuntimeException
import app.tether.core.generated.McpServerView
import app.tether.core.generated.McpToolView

/** The connection state of one server, as the core reports it. Unknown words count as not tried. */
enum class McpStatus {
    Connected,
    Failed,
    Disabled,
    NotTried,
    ;

    companion object {
        /** Maps the core's status word. */
        fun fromCore(value: String): McpStatus =
            when (value) {
                "connected" -> Connected
                "failed" -> Failed
                "disabled" -> Disabled
                else -> NotTried
            }
    }
}

/** The transport used by a saved server. */
enum class McpTransport {
    Https,
    Stdio,
    ;

    companion object {
        /** Maps the transport word from the core. */
        fun fromCore(value: String): McpTransport =
            if (value == "stdio") McpTransport.Stdio else McpTransport.Https
    }
}

/**
 * When a tool may run without asking. Any word other than "auto" counts as [Ask], the safe choice.
 */
enum class McpApproval(
    /** The word the core stores and expects. */
    val wire: String,
) {
    Ask("ask"),
    Auto("auto"),
    ;

    companion object {
        /** Maps the core's approval word. */
        fun fromCore(value: String): McpApproval = if (value == "auto") Auto else Ask
    }
}

/** One tool of a server. [description] is the server's text: show it as plain text only. */
data class McpTool(
    val name: String,
    val description: String,
    val enabled: Boolean,
    val approval: McpApproval,
)

/** One saved MCP server. Header values are never part of this type; only their names are. */
data class McpServer(
    val id: String,
    val name: String,
    val url: String,
    val transport: McpTransport = McpTransport.Https,
    val displayCommand: String? = null,
    val command: String? = null,
    val args: List<String> = emptyList(),
    val enabled: Boolean,
    val status: McpStatus,
    val headerNames: List<String>,
    val envNames: List<String> = emptyList(),
    val urlSecretNames: List<String> = emptyList(),
    val tools: List<McpTool>,
)

/** The kind of a saved key. Only the name of a key is ever saved in the UI type. */
enum class McpKeyKind {
    Header,
    Environment,
    UrlSecret,
}

/** One saved key name, shown on the detail screen. It never holds a value. */
data class McpSavedKey(
    val kind: McpKeyKind,
    val name: String,
)

/** The names of every saved key of [this] server: headers, then variables, then URL keys. */
fun McpServer.savedKeys(): List<McpSavedKey> =
    headerNames.map { McpSavedKey(McpKeyKind.Header, it) } +
        envNames.map { McpSavedKey(McpKeyKind.Environment, it) } +
        urlSecretNames.map { McpSavedKey(McpKeyKind.UrlSecret, it) }

/** One stdio environment value. [toString] never includes the value. */
class McpEnvironmentEntry(
    val name: String,
    val value: String,
) {
    override fun toString(): String = "McpEnvironmentEntry(name=$name, value=<hidden>)"
}

/** The result of a connection test. [Connected] carries the tool count the server advertised. */
sealed interface McpTestResult {
    /** The server answered with [toolCount] tools. */
    data class Connected(
        val toolCount: Int,
    ) : McpTestResult

    /** The test could not complete. The screens show the same words for every cause. */
    data object Failed : McpTestResult
}

/** A problem an MCP call reports. The screens choose the words; see [messageRes]. */
enum class McpProblem {
    InvalidName,
    InvalidUrl,
    InvalidCommand,
    ArgumentsTooLong,
    TooManyEnvironmentEntries,
    InvalidEnvironmentName,
    EnvironmentValueTooLong,
    InvalidHeaderName,
    TooManyHeaders,
    HeaderTooLong,
    NotFound,
    InvalidApproval,
    Unavailable,
    TestFailed,
    LinuxModeRequired,
    InvalidConfig,
    HeaderDenied,
    InvalidUrlSecret,
    DuplicateSecretName,
    SecretMissing,
    Unauthorized,
    TransportChange,
    NameTaken,
}

/**
 * An MCP call failed with [problem]. The cause is retained without exposing its message.
 */
class McpFailure(
    val problem: McpProblem,
    cause: Throwable? = null,
) : Exception(null, cause)

/** The core returned the exact masked command that must be shown before running it. */
class McpConfirmationRequired(
    val command: String,
    cause: Throwable? = null,
) : Exception(null, cause)

/**
 * A header the person typed. [toString] hides the value, so a logged state or failure never
 * carries it.
 */
class McpHeader(
    val name: String,
    val value: String,
) {
    override fun toString(): String = "McpHeader(name=$name, value=<hidden>)"
}

/** One value for a `${NAME}` placeholder in an address. [toString] hides the value. */
class McpUrlSecret(
    val name: String,
    val value: String,
) {
    override fun toString(): String = "McpUrlSecret(name=$name, value=<hidden>)"
}

/**
 * One saved secret in an update. A null [value] keeps the saved value. [toString] hides the value.
 */
class McpSecretUpdate(
    val name: String,
    val value: String?,
) {
    override fun toString(): String =
        "McpSecretUpdate(name=$name, value=${if (value == null) "<kept>" else "<hidden>"})"
}

/**
 * A change to a saved server. Each secret group that is null is left alone. A group that is set
 * replaces the saved group, so every name in it must be listed.
 */
data class McpServerUpdate(
    val id: String,
    val name: String,
    val url: String?,
    val command: String?,
    val args: List<String>?,
    val headers: List<McpSecretUpdate>?,
    val env: List<McpSecretUpdate>?,
    val urlSecrets: List<McpSecretUpdate>?,
)

/** The core's view of a server, as the UI type. */
fun McpServerView.toMcpServer(): McpServer =
    McpServer(
        id = id,
        name = name,
        url = url,
        transport = McpTransport.fromCore(transport),
        displayCommand = displayCommand,
        command = command,
        args = args,
        enabled = enabled,
        status = McpStatus.fromCore(status),
        headerNames = headerNames,
        envNames = envNames,
        urlSecretNames = urlSecretNames,
        tools = tools.map { it.toMcpTool() },
    )

/** The core's view of a tool, as the UI type. */
fun McpToolView.toMcpTool(): McpTool =
    McpTool(
        name = name,
        description = description,
        enabled = enabled,
        approval = McpApproval.fromCore(approval),
    )

/** The problem a core error stands for. No `else` branch, so a new core error breaks the build. */
internal fun McpRuntimeException.problem(): McpProblem =
    when (this) {
        is McpRuntimeException.InvalidName -> McpProblem.InvalidName
        is McpRuntimeException.InvalidUrl -> McpProblem.InvalidUrl
        is McpRuntimeException.InvalidCommand,
        is McpRuntimeException.ArgumentsTooLong,
        is McpRuntimeException.TooManyEnvironmentEntries,
        is McpRuntimeException.InvalidEnvironmentName,
        is McpRuntimeException.EnvironmentValueTooLong,
        -> stdioProblem()
        is McpRuntimeException.InvalidHeaderName,
        is McpRuntimeException.TooManyHeaders,
        is McpRuntimeException.HeaderTooLong,
        is McpRuntimeException.HeaderDenied,
        -> headerProblem()
        is McpRuntimeException.InvalidUrlSecretName,
        is McpRuntimeException.InvalidUrlSecretValue,
        is McpRuntimeException.UrlSecretMismatch,
        is McpRuntimeException.DuplicateSecretName,
        is McpRuntimeException.SecretMissing,
        -> secretProblem()
        is McpRuntimeException.NotFound,
        is McpRuntimeException.InvalidApproval,
        is McpRuntimeException.Unavailable,
        is McpRuntimeException.TestFailed,
        is McpRuntimeException.LinuxModeRequired,
        is McpRuntimeException.ConfirmationRequired,
        is McpRuntimeException.InvalidConfig,
        is McpRuntimeException.Unauthorized,
        is McpRuntimeException.TransportChange,
        is McpRuntimeException.NameTaken,
        -> serverProblem()
    }

private fun McpRuntimeException.stdioProblem(): McpProblem =
    when (this) {
        is McpRuntimeException.InvalidCommand -> McpProblem.InvalidCommand
        is McpRuntimeException.ArgumentsTooLong -> McpProblem.ArgumentsTooLong
        is McpRuntimeException.TooManyEnvironmentEntries -> McpProblem.TooManyEnvironmentEntries
        is McpRuntimeException.InvalidEnvironmentName -> McpProblem.InvalidEnvironmentName
        is McpRuntimeException.EnvironmentValueTooLong -> McpProblem.EnvironmentValueTooLong
        else -> error("Expected a stdio validation error")
    }

private fun McpRuntimeException.headerProblem(): McpProblem =
    when (this) {
        is McpRuntimeException.InvalidHeaderName -> McpProblem.InvalidHeaderName
        is McpRuntimeException.TooManyHeaders -> McpProblem.TooManyHeaders
        is McpRuntimeException.HeaderTooLong -> McpProblem.HeaderTooLong
        is McpRuntimeException.HeaderDenied -> McpProblem.HeaderDenied
        else -> error("Expected a header error")
    }

private fun McpRuntimeException.secretProblem(): McpProblem =
    when (this) {
        is McpRuntimeException.InvalidUrlSecretName,
        is McpRuntimeException.InvalidUrlSecretValue,
        is McpRuntimeException.UrlSecretMismatch,
        -> McpProblem.InvalidUrlSecret
        is McpRuntimeException.DuplicateSecretName -> McpProblem.DuplicateSecretName
        is McpRuntimeException.SecretMissing -> McpProblem.SecretMissing
        else -> error("Expected a secret error")
    }

private fun McpRuntimeException.serverProblem(): McpProblem =
    when (this) {
        is McpRuntimeException.NotFound -> McpProblem.NotFound
        is McpRuntimeException.InvalidApproval -> McpProblem.InvalidApproval
        is McpRuntimeException.Unavailable -> McpProblem.Unavailable
        is McpRuntimeException.TestFailed -> McpProblem.TestFailed
        is McpRuntimeException.LinuxModeRequired -> McpProblem.LinuxModeRequired
        is McpRuntimeException.ConfirmationRequired -> McpProblem.Unavailable
        is McpRuntimeException.InvalidConfig -> McpProblem.InvalidConfig
        is McpRuntimeException.Unauthorized -> McpProblem.Unauthorized
        is McpRuntimeException.TransportChange -> McpProblem.TransportChange
        is McpRuntimeException.NameTaken -> McpProblem.NameTaken
        else -> error("Expected a server error")
    }

/** The problem behind a failed call. Any other failure counts as [McpProblem.Unavailable]. */
internal fun Throwable.mcpProblem(): McpProblem =
    (this as? McpFailure)?.problem ?: McpProblem.Unavailable

/** The message for [problem]. Each one is a fixed string, so no core text reaches the screen. */
@StringRes
internal fun McpProblem.messageRes(): Int =
    when (this) {
        McpProblem.InvalidName -> R.string.mcp_error_invalid_name
        McpProblem.InvalidUrl -> R.string.mcp_error_invalid_url
        McpProblem.InvalidCommand,
        McpProblem.ArgumentsTooLong,
        McpProblem.TooManyEnvironmentEntries,
        McpProblem.InvalidEnvironmentName,
        McpProblem.EnvironmentValueTooLong,
        -> stdioMessageRes()
        McpProblem.InvalidHeaderName,
        McpProblem.TooManyHeaders,
        McpProblem.HeaderTooLong,
        McpProblem.HeaderDenied,
        -> headerMessageRes()
        McpProblem.InvalidUrlSecret,
        McpProblem.DuplicateSecretName,
        McpProblem.SecretMissing,
        -> secretMessageRes()
        McpProblem.NotFound,
        McpProblem.InvalidApproval,
        McpProblem.Unavailable,
        McpProblem.TestFailed,
        McpProblem.LinuxModeRequired,
        McpProblem.InvalidConfig,
        McpProblem.Unauthorized,
        McpProblem.TransportChange,
        McpProblem.NameTaken,
        -> serverMessageRes()
    }

@StringRes
private fun McpProblem.headerMessageRes(): Int =
    when (this) {
        McpProblem.InvalidHeaderName -> R.string.mcp_error_invalid_header_name
        McpProblem.TooManyHeaders -> R.string.mcp_error_too_many_headers
        McpProblem.HeaderTooLong -> R.string.mcp_error_header_too_long
        McpProblem.HeaderDenied -> R.string.mcp_error_header_denied
        else -> error("Expected a header problem")
    }

@StringRes
private fun McpProblem.secretMessageRes(): Int =
    when (this) {
        McpProblem.InvalidUrlSecret -> R.string.mcp_error_invalid_url_secret
        McpProblem.DuplicateSecretName -> R.string.mcp_error_duplicate_secret_name
        McpProblem.SecretMissing -> R.string.mcp_error_secret_missing
        else -> error("Expected a secret problem")
    }

@StringRes
private fun McpProblem.serverMessageRes(): Int =
    when (this) {
        McpProblem.NotFound -> R.string.mcp_error_not_found
        McpProblem.InvalidApproval -> R.string.mcp_error_invalid_approval
        McpProblem.Unavailable -> R.string.mcp_error_unavailable
        McpProblem.TestFailed -> R.string.mcp_error_test_failed
        McpProblem.LinuxModeRequired -> R.string.mcp_stdio_error_linux_required
        McpProblem.InvalidConfig -> R.string.mcp_error_invalid_config
        McpProblem.Unauthorized -> R.string.mcp_error_unauthorized
        McpProblem.TransportChange -> R.string.mcp_error_transport_change
        McpProblem.NameTaken -> R.string.mcp_error_name_taken
        else -> error("Expected a server problem")
    }

@StringRes
private fun McpProblem.stdioMessageRes(): Int =
    when (this) {
        McpProblem.InvalidCommand -> R.string.mcp_stdio_error_invalid_command
        McpProblem.ArgumentsTooLong -> R.string.mcp_stdio_error_arguments_too_long
        McpProblem.TooManyEnvironmentEntries -> R.string.mcp_stdio_error_too_many_environment
        McpProblem.InvalidEnvironmentName -> R.string.mcp_stdio_error_invalid_environment_name
        McpProblem.EnvironmentValueTooLong -> R.string.mcp_stdio_error_environment_value_too_long
        else -> error("Expected a stdio validation problem")
    }
