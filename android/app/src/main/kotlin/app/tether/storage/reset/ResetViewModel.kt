package app.tether.storage.reset

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * What the delete-all section shows. [busy] while the reset runs. [failed] after a core failure,
 * which keeps the sheet open for another try. [closing] once everything is deleted and the
 * process is about to end.
 */
data class ResetUiState(
    val busy: Boolean = false,
    val failed: Boolean = false,
    val closing: Boolean = false,
)

/**
 * Runs the app data reset when the user confirms. Only [confirm] starts it: opening or closing
 * the sheet never does. The reset runs on [io].
 */
class ResetViewModel(
    private val reset: AppDataReset,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ResetUiState())

    /** The screen state. */
    val state: StateFlow<ResetUiState> = mutableState.asStateFlow()

    /** Starts the reset. Ignored while one runs or after the app has started closing. */
    fun confirm() {
        val current = mutableState.value
        if (current.busy || current.closing) return
        mutableState.value = ResetUiState(busy = true)
        viewModelScope.launch {
            val result = withContext(io) { reset.reset() }
            mutableState.value =
                when (result) {
                    is ResetResult.Done -> ResetUiState(closing = true)
                    is ResetResult.Failed -> ResetUiState(failed = true)
                    ResetResult.AlreadyRunning -> ResetUiState()
                }
        }
    }
}
