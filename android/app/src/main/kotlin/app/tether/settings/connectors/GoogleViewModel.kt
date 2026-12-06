package app.tether.settings.connectors

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * State for the Google screen. Every Google call runs on [io]. [now] supplies the clock.
 *
 * A sign-in has two calls: the start call returns the code to show, and the completion call
 * waits until the person finishes in the browser. [cancelSignIn] and a new sign-in make the
 * results of older sign-ins stale, so a late result never overwrites the screen. The codes and
 * tokens are never logged.
 */
class GoogleViewModel(
    private val gateway: GoogleGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
    private val mutableState = MutableStateFlow(GoogleUiState())

    /** The screen state. */
    val state: StateFlow<GoogleUiState> = mutableState.asStateFlow()

    /** True from the start of a sign-in until its result is shown or dropped. */
    private var signInActive = false

    /** Counts the sign-ins and the cancels. A result made under an older count is dropped. */
    private var signInRound = 0

    init {
        refresh()
    }

    /**
     * Reads the status again. A failed first read shows Retry. A status already on screen stays
     * until the new read arrives, and a failed read keeps it. A read does nothing while a sign-in
     * runs, and its result is dropped when a sign-in starts after it.
     */
    fun refresh() {
        if (signInActive) return
        val round = signInRound
        mutableState.update { state ->
            if (state.screen is GoogleScreenState.Failed) {
                state.copy(screen = GoogleScreenState.Loading)
            } else {
                state
            }
        }
        viewModelScope.launch {
            callCore(io) { gateway.status() }
                .onSuccess { status -> showRead(round) { status.toScreen() } }
                .onFailure { error ->
                    showRead(round) { GoogleScreenState.Failed(error.toFailure()) }
                }
        }
    }

    /** Shows a read result, unless a sign-in made it stale or a failed read would hide a status. */
    private fun showRead(
        round: Int,
        screen: () -> GoogleScreenState,
    ) {
        if (round != signInRound || signInActive) return
        mutableState.update { state ->
            val next = screen()
            val keep = next is GoogleScreenState.Failed && state.screen.isSettled()
            if (keep) state else state.copy(screen = next)
        }
    }

    /** Starts a sign-in. A second call while one is running does nothing. */
    fun signIn() {
        if (signInActive) return
        signInActive = true
        val round = ++signInRound
        viewModelScope.launch { runSignIn(round) }
    }

    /** Stops the sign-in that is running and shows the signed-out screen at once. */
    fun cancelSignIn() {
        if (!signInActive) return
        signInActive = false
        signInRound++
        mutableState.update { it.copy(screen = GoogleScreenState.SignedOut(notice = null)) }
        viewModelScope.launch { callCore(io) { gateway.cancelSignIn() } }
    }

    /** Opens the disconnect confirmation. Nothing is signed out yet. */
    fun requestDisconnect() {
        mutableState.update { it.copy(confirmingDisconnect = true) }
    }

    /** Closes the disconnect confirmation without signing out. */
    fun dismissDisconnect() {
        mutableState.update { it.copy(confirmingDisconnect = false) }
    }

    /**
     * Signs out after the confirmation. When Google does not confirm that access ended, or the
     * call fails, the signed-out screen says so.
     */
    fun confirmDisconnect() {
        if (!mutableState.value.confirmingDisconnect) return
        viewModelScope.launch {
            val ended = callCore(io) { gateway.disconnect() }.getOrDefault(false)
            val notice = if (ended) null else GoogleNotice.DisconnectUnconfirmed
            mutableState.update {
                it.copy(
                    screen = GoogleScreenState.SignedOut(notice),
                    confirmingDisconnect = false,
                )
            }
        }
    }

    /** Clears the notice on the signed-out or signed-in screen. */
    fun dismissNotice() {
        mutableState.update { state ->
            when (val screen = state.screen) {
                is GoogleScreenState.SignedOut -> state.copy(screen = screen.copy(notice = null))
                is GoogleScreenState.SignedIn -> state.copy(screen = screen.copy(notice = null))
                else -> state
            }
        }
    }

    /** Runs the two sign-in calls, one after the other, and shows the result of each. */
    private suspend fun runSignIn(round: Int) {
        val code =
            callCore(io) { gateway.startSignIn() }.getOrElse { error ->
                finishSignIn(round, GoogleScreenState.SignedOut(error.toNotice()))
                return
            }
        if (round != signInRound) return
        mutableState.update {
            it.copy(screen = GoogleScreenState.SigningIn(code, openedAtMs = now()))
        }
        val screen: GoogleScreenState =
            callCore(io) { gateway.completeSignIn() }.fold(
                onSuccess = { account -> GoogleScreenState.SignedIn(account, notice = null) },
                onFailure = { error -> GoogleScreenState.SignedOut(error.toNotice()) },
            )
        finishSignIn(round, screen)
    }

    /** Shows the result of a sign-in, unless a cancel or a newer sign-in made it stale. */
    private fun finishSignIn(
        round: Int,
        screen: GoogleScreenState,
    ) {
        if (round != signInRound) return
        signInActive = false
        mutableState.update { it.copy(screen = screen) }
    }

    /** Leaving the screen ends a sign-in that is still waiting, so it cannot finish unseen. */
    override fun onCleared() {
        if (signInActive) {
            signInActive = false
            signInRound++
            gateway.cancelSignIn()
        }
    }

    companion object {
        fun factory(gateway: GoogleGateway) =
            viewModelFactory {
                initializer { GoogleViewModel(gateway) }
            }

        /** The screen a status stands for. */
        private fun GoogleStatus.toScreen(): GoogleScreenState =
            when {
                !available -> GoogleScreenState.NotAvailable
                signedIn -> GoogleScreenState.SignedIn(account, notice = null)
                else -> GoogleScreenState.SignedOut(notice = null)
            }

        /** Whether the screen shows a read status, as opposed to a load, a failure or a sign-in. */
        private fun GoogleScreenState.isSettled(): Boolean =
            this is GoogleScreenState.NotAvailable ||
                this is GoogleScreenState.SignedOut ||
                this is GoogleScreenState.SignedIn

        /** The failure a caught error stands for. Any other error is unknown. */
        private fun Throwable.toFailure(): GoogleFailure =
            (this as? GoogleCallFailed)?.failure ?: GoogleFailure.Unknown

        /** The notice for a sign-in that ended. A cancel shows no notice. */
        private fun Throwable.toNotice(): GoogleNotice? =
            when (this) {
                is GoogleCancelled -> null
                is GoogleCallFailed -> failure.toNotice()
                else -> GoogleNotice.Unknown
            }
    }
}
