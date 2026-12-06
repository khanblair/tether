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
 * State for a chat connector screen. Every connector call runs on [io]. [now] supplies the
 * clock, so tests control the countdown.
 *
 * A failed action keeps the old state on screen and sets [ConnectorUiState.failure]. The status is
 * read again after each action that succeeds, so the screen shows what the core now holds. The
 * token is never logged.
 */
class ConnectorViewModel(
    private val gateway: ConnectorsGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ConnectorUiState(nowMs = now()))

    /** The screen state. */
    val state: StateFlow<ConnectorUiState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the status again. A failed read shows Retry when nothing is loaded yet. */
    fun refresh() {
        viewModelScope.launch { reload() }
    }

    /** Keeps what the person typed. It clears the empty-field error and the last failure. */
    fun editToken(text: String) {
        mutableState.update { it.copy(tokenText = text, tokenEmpty = false, failure = null) }
    }

    /** Checks the typed token with the connector and saves it. An empty field makes no call. */
    fun saveToken() {
        val token = mutableState.value.tokenText.trim()
        if (token.isEmpty()) {
            mutableState.update { it.copy(tokenEmpty = true) }
            return
        }
        if (mutableState.value.saving) return
        mutableState.update { it.copy(saving = true, tokenEmpty = false, failure = null) }
        viewModelScope.launch {
            callCore(io) { gateway.saveToken(token) }
                .onSuccess {
                    mutableState.update { it.copy(saving = false, tokenText = "") }
                    reload()
                }.onFailure { error ->
                    mutableState.update { it.copy(saving = false, failure = error.toFailure()) }
                }
        }
    }

    /** Opens a pairing window and shows its code. */
    fun startPairing() {
        launchCall({ gateway.startPairing() }) { offer ->
            mutableState.update {
                it.copy(pairing = offer, pairingExpired = false, nowMs = now())
            }
        }
    }

    /** Removes the link to one chat. */
    fun unpair(chatId: String) {
        launchCall({ gateway.unpair(chatId) })
    }

    /** Opens the remove confirmation. Nothing is removed yet. */
    fun requestClear() {
        mutableState.update { it.copy(confirmingClear = true, failure = null) }
    }

    /** Closes the remove confirmation without removing anything. */
    fun dismissClear() {
        mutableState.update { it.copy(confirmingClear = false) }
    }

    /** Removes the token and every linked chat, after the confirmation. */
    fun confirmClear() {
        launchCall({ gateway.clear() }) {
            mutableState.update {
                it.copy(confirmingClear = false, pairing = null, tokenText = "")
            }
        }
    }

    /** Turns the connector service on when it is off, and off when it is on. */
    fun toggleService() {
        val content = mutableState.value.screen as? ConnectorScreenState.Content ?: return
        val on = !content.status.serviceOn
        launchCall({ gateway.setServiceOn(on) })
    }

    /** Moves the clock on. The countdown ends and the code goes away when its window closes. */
    fun tick() {
        val nowMs = now()
        mutableState.update { state ->
            val offer = state.pairing
            if (offer != null && pairingCountdown(offer.openUntilMs, nowMs) == null) {
                state.copy(nowMs = nowMs, pairing = null, pairingExpired = true)
            } else {
                state.copy(nowMs = nowMs)
            }
        }
    }

    /** Runs one call, then reads the status again. A call made while another runs is dropped. */
    private fun <T> launchCall(
        call: () -> T,
        onDone: (T) -> Unit = {},
    ) {
        if (mutableState.value.busy) return
        mutableState.update { it.copy(busy = true, failure = null) }
        viewModelScope.launch {
            callCore(io, call)
                .onSuccess { value ->
                    onDone(value)
                    reload()
                }.onFailure { error ->
                    mutableState.update { it.copy(busy = false, failure = error.toFailure()) }
                }
        }
    }

    /** Reads the status. A failed read keeps the old status when one is on screen. */
    private suspend fun reload() {
        callCore(io) { gateway.status() }
            .onSuccess { status ->
                mutableState.update {
                    it.copy(
                        busy = false,
                        failure = null,
                        screen = ConnectorScreenState.Content(status),
                        nowMs = now(),
                    )
                }
            }.onFailure { error ->
                showReadFailure(error.toFailure())
            }
    }

    private fun showReadFailure(failure: ConnectorFailure) {
        mutableState.update { state ->
            if (state.screen is ConnectorScreenState.Content) {
                state.copy(busy = false, failure = failure)
            } else {
                state.copy(busy = false, screen = ConnectorScreenState.Failed(failure))
            }
        }
    }

    companion object {
        fun factory(gateway: ConnectorsGateway) =
            viewModelFactory {
                initializer { ConnectorViewModel(gateway) }
            }

        /** The failure a caught error stands for. Any other error is unknown. */
        private fun Throwable.toFailure(): ConnectorFailure =
            (this as? ConnectorCallFailed)?.failure ?: ConnectorFailure.Unknown
    }
}
