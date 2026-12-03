package app.tether.session.tools

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.providers.callCore
import app.tether.session.SessionGateway
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** The marker that ends a stored preview, such as "[812 bytes elided, full output stored: b1]". */
private val ELIDED_MARKER =
    Regex("""\[\d+ bytes elided, full output stored: ([^\]\s]+)\]""")

/** The blob id of the full output that [output] points to, or null when it holds it all. */
fun elidedBlobId(output: String): String? = ELIDED_MARKER.find(output)?.groupValues?.get(1)

/** Returns the blob id when the card can offer the full-output loader. */
internal fun loadableFullOutputBlobId(
    output: String,
    onLoadFullOutput: ((String) -> Unit)?,
): String? = if (onLoadFullOutput == null) null else elidedBlobId(output)

/** The load state of one full output: not asked for, loading, loaded, or failed. */
sealed interface FullOutputState {
    /** Not asked for yet. */
    data object Idle : FullOutputState

    /** The core call is running. */
    data object Loading : FullOutputState

    /** The full text. [truncated] is true when it passed the 4 MiB cap. */
    data class Loaded(
        val text: String,
        val truncated: Boolean,
    ) : FullOutputState

    /** The call failed. The card offers to try again. */
    data object Failed : FullOutputState
}

/**
 * Loads the full output of offloaded tool results for one session. Each blob loads once: a
 * request for a blob that is loading or loaded does nothing. The read runs on [io].
 */
class FullOutputViewModel(
    private val sessionId: String,
    private val gateway: SessionGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableStates = MutableStateFlow<Map<String, FullOutputState>>(emptyMap())

    /** The load state of every blob asked for so far, by blob id. */
    val states: StateFlow<Map<String, FullOutputState>> = mutableStates.asStateFlow()

    /** Reads the full output stored under [blobId]. A failed blob can be asked for again. */
    fun load(blobId: String) {
        val current = mutableStates.value[blobId]
        if (current == FullOutputState.Loading || current is FullOutputState.Loaded) return
        mutableStates.update { it + (blobId to FullOutputState.Loading) }
        viewModelScope.launch {
            val result = callCore(io) { gateway.toolResultFull(sessionId, blobId) }
            val next =
                result.fold(
                    onSuccess = { FullOutputState.Loaded(it.text, it.truncated) },
                    onFailure = { FullOutputState.Failed },
                )
            mutableStates.update { it + (blobId to next) }
        }
    }
}
