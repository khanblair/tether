package app.tether.settings.mcp

/** What the core returns when a sign-in begins. */
sealed interface McpSignInStart {
    /** The browser should open [authorizeUrl]. Pass [signInId] to wait and to cancel. */
    data class Ready(
        val signInId: String,
        val authorizeUrl: String,
    ) : McpSignInStart

    /** The login service at [host] has no automatic registration. The person pastes a client ID. */
    data class NeedsClientId(
        val host: String,
    ) : McpSignInStart
}

/** Where a sign-in is. */
enum class McpSignInPhase {
    Idle,
    Starting,
    NeedsClientId,
    WaitingForBrowser,
    Failed,
}

/**
 * The sign-in state of one server screen. [clientIdHost] is set in [McpSignInPhase.NeedsClientId].
 * [problem] is set in [McpSignInPhase.Failed]; the screen turns it into a fixed sentence.
 */
data class McpSignInState(
    val phase: McpSignInPhase = McpSignInPhase.Idle,
    val clientIdHost: String? = null,
    val problem: McpProblem? = null,
)

/** What the sign-in row and the client ID sheet send back to the screen. */
data class McpSignInHandlers(
    val onSignIn: () -> Unit = {},
    val onCancel: () -> Unit = {},
    val onSignOut: () -> Unit = {},
    val onDismissProblem: () -> Unit = {},
    val onSubmitClientId: (clientId: String, clientSecret: String?) -> Unit = { _, _ -> },
)
