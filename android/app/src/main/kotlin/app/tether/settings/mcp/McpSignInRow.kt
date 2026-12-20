package app.tether.settings.mcp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import app.tether.R
import app.tether.design.TetherIcons
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.PrimaryButton
import app.tether.design.components.SecondaryButton
import app.tether.design.components.TetherIcon
import app.tether.design.components.TetherTextButton
import app.tether.design.components.TextButtonTone
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace

/**
 * The OAuth sign-in block of an HTTPS server. It draws nothing for a stdio server, or when the
 * server needs no sign-in and is not signed in. It never shows a token or a client secret.
 */
@Composable
fun McpSignInRow(
    server: McpServer,
    state: McpSignInState,
    onSignIn: () -> Unit,
    onCancel: () -> Unit,
    onSignOut: () -> Unit,
    onDismissProblem: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!server.showsSignInRow(state)) return
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .background(TetherTheme.colors.surfaceSunken, RoundedCornerShape(TetherRadius.md))
                .padding(TetherSpace.space4),
        verticalArrangement = Arrangement.spacedBy(TetherSpace.space2),
    ) {
        when {
            state.phase == McpSignInPhase.Starting -> StartingLine()
            state.phase == McpSignInPhase.WaitingForBrowser -> WaitingLine(onCancel = onCancel)
            state.phase == McpSignInPhase.Failed ->
                FailedLine(
                    problem = state.problem,
                    onTryAgain = onSignIn,
                    onDismiss = onDismissProblem,
                )
            // A refused token still counts as signed in, but the person must sign in again.
            server.status != McpStatus.NeedsSignIn && server.signedIn ->
                SignedInLine(onSignOut = onSignOut)
            else -> NeedsSignInLine(onSignIn = onSignIn)
        }
    }
}

/** True for an HTTPS server that needs sign-in, is signed in, or has a sign-in in progress. */
private fun McpServer.showsSignInRow(state: McpSignInState): Boolean =
    transport == McpTransport.Https &&
        (status == McpStatus.NeedsSignIn || signedIn || state.phase != McpSignInPhase.Idle)

/** The title, a line about the login page, and the Sign in button. */
@Composable
private fun NeedsSignInLine(onSignIn: () -> Unit) {
    Text(
        text = stringResource(R.string.mcp_signin_needs_title),
        style = MaterialTheme.typography.titleSmall,
        color = TetherTheme.colors.text,
        modifier = Modifier.semantics { heading() },
    )
    Text(
        text = stringResource(R.string.mcp_signin_needs_body),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text2,
    )
    PrimaryButton(
        label = stringResource(R.string.mcp_signin_sign_in),
        onClick = onSignIn,
        modifier = Modifier.fillMaxWidth(),
    )
}

/** A spinner and the line that the login page is opening. */
@Composable
private fun StartingLine() {
    Row(verticalAlignment = Alignment.CenterVertically) {
        CircularProgressIndicator(
            modifier = Modifier.size(TetherSize.touchMin / 2),
            color = TetherTheme.colors.text2,
            strokeWidth = TetherSpace.space1 / 2,
        )
        Spacer(Modifier.width(TetherSpace.space3))
        Text(
            text = stringResource(R.string.mcp_signin_starting),
            style = MaterialTheme.typography.bodyMedium,
            color = TetherTheme.colors.text2,
        )
    }
}

/** The line that the browser has the sign-in, and a Cancel text button. */
@Composable
private fun WaitingLine(onCancel: () -> Unit) {
    Text(
        text = stringResource(R.string.mcp_signin_waiting),
        style = MaterialTheme.typography.bodyMedium,
        color = TetherTheme.colors.text,
    )
    TetherTextButton(
        label = stringResource(R.string.mcp_signin_cancel),
        onClick = onCancel,
    )
}

/** The problem sentence, a Try again button, and a Dismiss text button. */
@Composable
private fun FailedLine(
    problem: McpProblem?,
    onTryAgain: () -> Unit,
    onDismiss: () -> Unit,
) {
    InlineBanner(
        text =
            problem?.let { stringResource(it.messageRes()) }
                ?: stringResource(R.string.mcp_signin_sign_in_failed),
        tone = BannerTone.Danger,
    )
    SecondaryButton(
        label = stringResource(R.string.mcp_signin_try_again),
        onClick = onTryAgain,
        modifier = Modifier.fillMaxWidth(),
    )
    TetherTextButton(
        label = stringResource(R.string.mcp_dismiss),
        onClick = onDismiss,
    )
}

/** The signed-in mark and a Sign out text button in the danger tone. */
@Composable
private fun SignedInLine(onSignOut: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        TetherIcon(
            icon = TetherIcons.CircleCheck,
            contentDescription = null,
            tint = TetherTheme.colors.success,
        )
        Spacer(Modifier.width(TetherSpace.space2))
        Text(
            text = stringResource(R.string.mcp_signin_signed_in),
            style = MaterialTheme.typography.titleSmall,
            color = TetherTheme.colors.text,
        )
    }
    TetherTextButton(
        label = stringResource(R.string.mcp_signin_sign_out),
        onClick = onSignOut,
        tone = TextButtonTone.Danger,
    )
}
