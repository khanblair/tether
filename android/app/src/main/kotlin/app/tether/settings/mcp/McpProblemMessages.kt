package app.tether.settings.mcp

import androidx.annotation.StringRes
import app.tether.R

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
        McpProblem.SignInFailed,
        McpProblem.SignInCancelled,
        McpProblem.SignInTimedOut,
        McpProblem.SignInDenied,
        -> signInMessageRes()
    }

@StringRes
private fun McpProblem.signInMessageRes(): Int =
    when (this) {
        McpProblem.SignInFailed -> R.string.mcp_problem_sign_in_failed
        McpProblem.SignInCancelled -> R.string.mcp_problem_sign_in_cancelled
        McpProblem.SignInTimedOut -> R.string.mcp_problem_sign_in_timed_out
        McpProblem.SignInDenied -> R.string.mcp_problem_sign_in_denied
        else -> error("Expected a sign-in problem")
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
