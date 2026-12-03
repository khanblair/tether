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
    val enabled: Boolean,
    val status: McpStatus,
    val headerNames: List<String>,
    val envNames: List<String> = emptyList(),
    val tools: List<McpTool>,
)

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

/** The core's view of a server, as the UI type. */
fun McpServerView.toMcpServer(): McpServer =
    McpServer(
        id = id,
        name = name,
        url = url,
        transport = McpTransport.fromCore(transport),
        displayCommand = displayCommand,
        enabled = enabled,
        status = McpStatus.fromCore(status),
        headerNames = headerNames,
        envNames = envNames,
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
        is McpRuntimeException.InvalidHeaderName -> McpProblem.InvalidHeaderName
        is McpRuntimeException.TooManyHeaders -> McpProblem.TooManyHeaders
        is McpRuntimeException.HeaderTooLong -> McpProblem.HeaderTooLong
        is McpRuntimeException.NotFound -> McpProblem.NotFound
        is McpRuntimeException.InvalidApproval -> McpProblem.InvalidApproval
        is McpRuntimeException.Unavailable -> McpProblem.Unavailable
        is McpRuntimeException.TestFailed -> McpProblem.TestFailed
        is McpRuntimeException.LinuxModeRequired -> McpProblem.LinuxModeRequired
        is McpRuntimeException.ConfirmationRequired -> McpProblem.Unavailable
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
        McpProblem.InvalidHeaderName -> R.string.mcp_error_invalid_header_name
        McpProblem.TooManyHeaders -> R.string.mcp_error_too_many_headers
        McpProblem.HeaderTooLong -> R.string.mcp_error_header_too_long
        McpProblem.NotFound -> R.string.mcp_error_not_found
        McpProblem.InvalidApproval -> R.string.mcp_error_invalid_approval
        McpProblem.Unavailable -> R.string.mcp_error_unavailable
        McpProblem.TestFailed -> R.string.mcp_error_test_failed
        McpProblem.LinuxModeRequired -> R.string.mcp_stdio_error_linux_required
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
