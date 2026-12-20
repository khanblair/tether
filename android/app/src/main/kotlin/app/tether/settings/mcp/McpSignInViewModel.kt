package app.tether.settings.mcp

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import app.tether.providers.callCore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * State holder for the OAuth sign-in of one server. Every core call runs on [io]. The client
 * secret is passed to the gateway and never kept in a field or in the state. [openUrl] tells the
 * screen to open the browser. [finished] tells the screen to read the server list again.
 */
class McpSignInViewModel(
    private val gateway: McpGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(McpSignInState())

    /** The sign-in screen state. */
    val state: StateFlow<McpSignInState> = mutableState.asStateFlow()

    private val openUrlChannel = Channel<String>(Channel.BUFFERED)

    /** Each URL sent here should be opened in the browser. It waits until the screen collects. */
    val openUrl: Flow<String> = openUrlChannel.receiveAsFlow()

    private val finishedChannel = Channel<Unit>(Channel.CONFLATED)

    /** Sent once after a sign-in or a sign-out succeeds. */
    val finished: Flow<Unit> = finishedChannel.receiveAsFlow()

    /** The sign-in this model waits on. It is null when nothing waits, or after a cancel. */
    private var waitingId: String? = null

    /** Starts a sign-in for [serverId] without a client ID. The core may ask for one. */
    fun start(serverId: String) {
        if (!canStart()) return
        begin(serverId, clientId = null, clientSecret = null)
    }

    /**
     * Starts the sign-in again with the client ID the person pasted. A blank ID does nothing. A
     * blank secret is sent as null.
     */
    fun submitClientId(
        serverId: String,
        clientId: String,
        clientSecret: String?,
    ) {
        val id = clientId.trim()
        if (mutableState.value.phase != McpSignInPhase.NeedsClientId || id.isEmpty()) return
        begin(serverId, id, clientSecret?.takeIf { it.isNotBlank() })
    }

    /**
     * Backs out of the sign-in. In [McpSignInPhase.NeedsClientId] the form closes. While the
     * browser is open, the core is told to cancel, and the screen goes idle at once.
     */
    fun cancel() {
        when (mutableState.value.phase) {
            McpSignInPhase.NeedsClientId -> mutableState.update { McpSignInState() }
            McpSignInPhase.WaitingForBrowser -> cancelWaiting()
            else -> Unit
        }
    }

    /** The user closed the problem message. A failed sign-in goes back to idle. */
    fun dismissProblem() {
        mutableState.update {
            if (it.phase == McpSignInPhase.Failed) McpSignInState() else it
        }
    }

    /** Removes the saved tokens of [serverId]. Not allowed while a sign-in is in progress. */
    fun signOut(serverId: String) {
        if (inProgress()) return
        viewModelScope.launch {
            callCore(io) { gateway.signOut(serverId) }
                .onSuccess {
                    mutableState.update { McpSignInState() }
                    finishedChannel.trySend(Unit)
                }.onFailure { failure -> fail(failure) }
        }
    }

    /** Stops a wait that is still running when the screen goes away. */
    override fun onCleared() {
        val id = waitingId ?: return
        waitingId = null
        CoroutineScope(io).launch { callCore(io) { gateway.signInCancel(id) } }
    }

    private fun canStart(): Boolean {
        val phase = mutableState.value.phase
        return phase == McpSignInPhase.Idle || phase == McpSignInPhase.Failed
    }

    private fun inProgress(): Boolean {
        val phase = mutableState.value.phase
        return phase == McpSignInPhase.Starting || phase == McpSignInPhase.WaitingForBrowser
    }

    private fun begin(
        serverId: String,
        clientId: String?,
        clientSecret: String?,
    ) {
        mutableState.update { McpSignInState(phase = McpSignInPhase.Starting) }
        viewModelScope.launch {
            callCore(io) { gateway.signInBegin(serverId, clientId, clientSecret) }
                .onSuccess { start -> afterBegin(start) }
                .onFailure { failure -> fail(failure) }
        }
    }

    private suspend fun afterBegin(start: McpSignInStart) {
        when (start) {
            is McpSignInStart.NeedsClientId ->
                mutableState.update {
                    McpSignInState(McpSignInPhase.NeedsClientId, clientIdHost = start.host)
                }
            is McpSignInStart.Ready -> waitForBrowser(start)
        }
    }

    private suspend fun waitForBrowser(ready: McpSignInStart.Ready) {
        waitingId = ready.signInId
        openUrlChannel.trySend(ready.authorizeUrl)
        mutableState.update { McpSignInState(phase = McpSignInPhase.WaitingForBrowser) }
        callCore(io) { gateway.signInWait(ready.signInId) }
            .onSuccess { succeeded(ready.signInId) }
            .onFailure { failure ->
                // A wait that was cancelled ends with a failure. That failure is not shown.
                if (waitingId == ready.signInId) fail(failure)
            }
    }

    private suspend fun succeeded(signInId: String) {
        if (waitingId == signInId) {
            waitingId = null
            mutableState.update { McpSignInState() }
        }
        finishedChannel.trySend(Unit)
    }

    private fun cancelWaiting() {
        val id = waitingId ?: return
        waitingId = null
        mutableState.update { McpSignInState() }
        viewModelScope.launch { callCore(io) { gateway.signInCancel(id) } }
    }

    private fun fail(failure: Throwable) {
        waitingId = null
        mutableState.update {
            McpSignInState(phase = McpSignInPhase.Failed, problem = failure.mcpProblem())
        }
    }

    companion object {
        /** Builds the sign-in model with [gateway]. */
        fun factory(gateway: McpGateway) =
            viewModelFactory { initializer { McpSignInViewModel(gateway) } }
    }
}
