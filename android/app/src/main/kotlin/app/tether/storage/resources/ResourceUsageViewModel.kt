package app.tether.storage.resources

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * What the resource card shows. [usage] is null until a read works. [failed] is true when the
 * last read did not work; the card then shows a dash for every number.
 */
@Immutable
data class ResourceUiState(
    val loading: Boolean = true,
    val usage: AppResources? = null,
    val failed: Boolean = false,
)

/** Reads the readout when the screen opens and again on Refresh. There is no polling loop. */
class ResourceUsageViewModel(
    private val gateway: ResourceGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ResourceUiState())

    /** The screen state. */
    val state: StateFlow<ResourceUiState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the readout again. */
    fun refresh() {
        mutableState.update { it.copy(loading = true) }
        viewModelScope.launch(io) {
            val result = runCatching { gateway.usage() }
            mutableState.update {
                result.fold(
                    onSuccess = { usage -> ResourceUiState(loading = false, usage = usage) },
                    onFailure = { ResourceUiState(loading = false, failed = true) },
                )
            }
        }
    }
}
