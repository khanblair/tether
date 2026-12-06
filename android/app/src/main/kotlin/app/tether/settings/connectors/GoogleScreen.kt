package app.tether.settings.connectors

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.tether.R
import app.tether.design.TetherTheme
import app.tether.design.components.BannerTone
import app.tether.design.components.InlineBanner
import app.tether.design.components.ListGroup
import app.tether.design.tokens.TetherRadius
import app.tether.design.tokens.TetherSize
import app.tether.design.tokens.TetherSpace
import app.tether.settings.SettingsPage

private const val SKELETON_ROWS = 2
private const val SKELETON_LABEL_WIDTH = 0.6f

/**
 * The Google screen: sign in with the device code, the signed-in account, and disconnect.
 * [viewModel] holds the state and runs the calls.
 */
@Composable
fun GoogleScreen(
    viewModel: GoogleViewModel,
    onBack: () -> Unit,
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val handlers =
        GoogleHandlers(
            onSignIn = viewModel::signIn,
            onCancelSignIn = viewModel::cancelSignIn,
            onRetry = viewModel::refresh,
            onRequestDisconnect = viewModel::requestDisconnect,
            onConfirmDisconnect = viewModel::confirmDisconnect,
            onDismissDisconnect = viewModel::dismissDisconnect,
        )
    SettingsPage(title = stringResource(R.string.google_title), onBack = onBack) {
        GoogleBody(state = state, handlers = handlers)
    }
}

/** The callbacks of the Google screen. The screen passes the ViewModel's functions in. */
data class GoogleHandlers(
    val onSignIn: () -> Unit,
    val onCancelSignIn: () -> Unit,
    val onRetry: () -> Unit,
    val onRequestDisconnect: () -> Unit,
    val onConfirmDisconnect: () -> Unit,
    val onDismissDisconnect: () -> Unit,
)

/** The body for each state, then the disconnect confirmation when it is open. */
@Composable
internal fun GoogleBody(
    state: GoogleUiState,
    handlers: GoogleHandlers,
) {
    when (val screen = state.screen) {
        GoogleScreenState.Loading -> GoogleSkeleton()
        is GoogleScreenState.Failed ->
            InlineBanner(
                text = stringResource(screen.failure.toNotice().messageRes()),
                tone = BannerTone.Danger,
                actionLabel = stringResource(R.string.connectors_retry),
                onAction = handlers.onRetry,
            )
        GoogleScreenState.NotAvailable -> GoogleUnavailable()
        is GoogleScreenState.SignedOut ->
            GoogleSignedOut(notice = screen.notice, onSignIn = handlers.onSignIn)
        is GoogleScreenState.SigningIn ->
            GoogleSigningIn(code = screen.code, onCancel = handlers.onCancelSignIn)
        is GoogleScreenState.SignedIn ->
            GoogleSignedIn(
                account = screen.account,
                notice = screen.notice,
                onDisconnect = handlers.onRequestDisconnect,
            )
    }
    if (state.confirmingDisconnect) {
        GoogleDisconnectSheet(
            onConfirm = handlers.onConfirmDisconnect,
            onDismiss = handlers.onDismissDisconnect,
        )
    }
}

/** The loading state: grey bars in place of the content, with one spoken label. */
@Composable
internal fun GoogleSkeleton() {
    val label = stringResource(R.string.google_loading)
    ListGroup(modifier = Modifier.semantics { contentDescription = label }) {
        repeat(SKELETON_ROWS) { index ->
            if (index > 0) HorizontalDivider(color = TetherTheme.colors.line)
            Column(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .height(TetherSize.touchMin)
                        .padding(horizontal = TetherSpace.space4),
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    modifier =
                        Modifier
                            .fillMaxWidth(SKELETON_LABEL_WIDTH)
                            .height(TetherSpace.space3)
                            .clip(RoundedCornerShape(TetherRadius.sm))
                            .background(TetherTheme.colors.surfaceSunken),
                )
            }
        }
    }
}
