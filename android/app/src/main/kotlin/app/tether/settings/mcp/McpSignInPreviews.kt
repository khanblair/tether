package app.tether.settings.mcp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.tokens.TetherSpace

private val signInServer =
    McpServer(
        id = "docs-search",
        name = "docs-search",
        url = "https://mcp.example.com/docs",
        enabled = true,
        status = McpStatus.NeedsSignIn,
        headerNames = emptyList(),
        tools = emptyList(),
    )

private val signedInServer = signInServer.copy(status = McpStatus.Connected, signedIn = true)

@Preview(name = "MCP sign-in, needs sign in, light", showBackground = true)
@Composable
internal fun McpSignInNeedsLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        SignInSample(server = signInServer, state = McpSignInState())
    }
}

@Preview(name = "MCP sign-in, opening the login page, dark", showBackground = true)
@Composable
internal fun McpSignInStartingDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        SignInSample(
            server = signInServer,
            state = McpSignInState(phase = McpSignInPhase.Starting),
        )
    }
}

@Preview(name = "MCP sign-in, waiting for the browser, light", showBackground = true)
@Composable
internal fun McpSignInWaitingLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        SignInSample(
            server = signInServer,
            state = McpSignInState(phase = McpSignInPhase.WaitingForBrowser),
        )
    }
}

@Preview(name = "MCP sign-in, failed, dark", showBackground = true)
@Composable
internal fun McpSignInFailedDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        SignInSample(
            server = signInServer,
            state =
                McpSignInState(
                    phase = McpSignInPhase.Failed,
                    problem = McpProblem.SignInFailed,
                ),
        )
    }
}

@Preview(name = "MCP sign-in, signed in, light", showBackground = true)
@Composable
internal fun McpSignInSignedInLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        SignInSample(server = signedInServer, state = McpSignInState())
    }
}

@Preview(name = "MCP client ID sheet, empty, light", showBackground = true)
@Composable
internal fun McpClientIdLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        Column(modifier = Modifier.padding(TetherSpace.space4)) {
            McpClientIdForm(host = "auth.example.com", onSubmit = { _, _ -> }, onCancel = {})
        }
    }
}

@Preview(name = "MCP client ID sheet, dark", showBackground = true)
@Composable
internal fun McpClientIdDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        Column(modifier = Modifier.padding(TetherSpace.space4)) {
            McpClientIdForm(host = "mcp.example.com", onSubmit = { _, _ -> }, onCancel = {})
        }
    }
}

@Composable
private fun SignInSample(
    server: McpServer,
    state: McpSignInState,
) {
    Column(modifier = Modifier.padding(TetherSpace.space4)) {
        McpSignInRow(
            server = server,
            state = state,
            onSignIn = {},
            onCancel = {},
            onSignOut = {},
            onDismissProblem = {},
        )
    }
}
