package app.tether.session.context

import androidx.compose.runtime.Immutable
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
 * What the Context screen shows. [loading] stays true until the first read finishes. [report] is
 * null until a read succeeds. [failed] is true after a read that did not succeed.
 */
@Immutable
data class ContextUiState(
    val loading: Boolean = true,
    val failed: Boolean = false,
    val report: ContextReport? = null,
)

/**
 * State holder for the Context screen. The gateway blocks, so it is read on [io]. [retry] reads
 * it again after a failure.
 */
class ContextViewModel(
    private val gateway: ContextGateway,
    private val sessionId: String,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ContextUiState())

    /** The screen state. */
    val state: StateFlow<ContextUiState> = mutableState.asStateFlow()

    init {
        load()
    }

    /** Reads the context again after a failure. */
    fun retry() {
        mutableState.update { it.copy(loading = true, failed = false) }
        load()
    }

    private fun load() {
        viewModelScope.launch {
            callCore(io) { gateway.breakdown(sessionId) }
                .onSuccess { report ->
                    mutableState.value = ContextUiState(loading = false, report = report)
                }.onFailure {
                    mutableState.value = ContextUiState(loading = false, failed = true)
                }
        }
    }

    companion object {
        /** Builds the Context model for the session [sessionId]. */
        fun factory(
            gateway: ContextGateway,
            sessionId: String,
        ) = viewModelFactory {
            initializer { ContextViewModel(gateway, sessionId) }
        }
    }
}
