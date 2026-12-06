package app.tether.settings.connectors

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import app.tether.design.TetherTheme
import app.tether.design.ThemeMode
import app.tether.design.tokens.TetherSpace

private val sampleCode =
    GoogleCode(
        userCode = "ABCD-EFGH",
        verificationUrl = "https://www.google.com/device",
        expiresInSeconds = 1_800L,
    )

private val noGoogleHandlers =
    GoogleHandlers(
        onSignIn = {},
        onCancelSignIn = {},
        onRetry = {},
        onRequestDisconnect = {},
        onConfirmDisconnect = {},
        onDismissDisconnect = {},
    )

@Composable
private fun GoogleSample(state: GoogleUiState) {
    Column(
        modifier = Modifier.padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space3),
    ) {
        GoogleBody(state = state, handlers = noGoogleHandlers)
    }
}

@Preview(name = "Google, loading, light", showBackground = true)
@Composable
internal fun GoogleLoadingLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(GoogleUiState(screen = GoogleScreenState.Loading))
    }
}

@Preview(name = "Google, not available, light", showBackground = true)
@Composable
internal fun GoogleUnavailableLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(GoogleUiState(screen = GoogleScreenState.NotAvailable))
    }
}

@Preview(name = "Google, signed out, light", showBackground = true)
@Composable
internal fun GoogleSignedOutLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(GoogleUiState(screen = GoogleScreenState.SignedOut(notice = null)))
    }
}

@Preview(name = "Google, signed out after a declined sign-in, dark", showBackground = true)
@Composable
internal fun GoogleDeclinedDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        GoogleSample(
            GoogleUiState(screen = GoogleScreenState.SignedOut(notice = GoogleNotice.Denied)),
        )
    }
}

@Preview(name = "Google, signing in, light", showBackground = true)
@Composable
internal fun GoogleSigningInLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(
            GoogleUiState(
                screen = GoogleScreenState.SigningIn(code = sampleCode, openedAtMs = 0L),
            ),
        )
    }
}

@Preview(name = "Google, signed in, dark", showBackground = true)
@Composable
internal fun GoogleSignedInDarkPreview() {
    TetherTheme(mode = ThemeMode.Dark) {
        GoogleSample(
            GoogleUiState(
                screen = GoogleScreenState.SignedIn(account = "blair@example.com", notice = null),
            ),
        )
    }
}

@Preview(name = "Google, signed in with a long address, light", showBackground = true)
@Composable
internal fun GoogleSignedInLongLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(
            GoogleUiState(
                screen =
                    GoogleScreenState.SignedIn(
                        account = "blair.long.address.for.testing@example-company.co.ug",
                        notice = null,
                    ),
            ),
        )
    }
}

@Preview(name = "Google, read failed, light", showBackground = true)
@Composable
internal fun GoogleReadFailedLightPreview() {
    TetherTheme(mode = ThemeMode.Light) {
        GoogleSample(GoogleUiState(screen = GoogleScreenState.Failed(GoogleFailure.Offline)))
    }
}
