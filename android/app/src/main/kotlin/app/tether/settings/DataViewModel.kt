package app.tether.settings

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.storage.AppStats
import app.tether.storage.AppStatsSource
import app.tether.storage.DeviceSpace
import app.tether.workspace.WorkspaceDataPaths
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * What the storage screen shows. [usage] is null until the first read. [appStats] and
 * [deviceSpace] are null when the system did not give a number. [cacheFailed] is true when a
 * clear left files behind, and [clearedBytes] is what the last clear freed.
 */
@Immutable
data class DataUiState(
    val usage: StorageUsage? = null,
    val paths: WorkspaceDataPaths? = null,
    val appStats: AppStats? = null,
    val deviceSpace: DeviceSpace? = null,
    val clearing: Boolean = false,
    val cacheFailed: Boolean = false,
    val clearedBytes: Long = 0L,
)

/**
 * Reads storage sizes and clears the caches. Disk and system work runs on [io]. [appStats] is
 * optional: without it the app rows show "Size unknown".
 */
class DataViewModel(
    private val source: StorageSource,
    private val onCacheCleared: (Long) -> Unit,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val appStats: AppStatsSource? = null,
) : ViewModel() {
    private val mutableState = MutableStateFlow(DataUiState())

    /** The screen state. */
    val state: StateFlow<DataUiState> = mutableState.asStateFlow()

    init {
        refresh()
    }

    /** Reads the sizes again. */
    fun refresh() {
        viewModelScope.launch(io) {
            val usage = source.usage()
            val stats = appStats?.appStats()
            val space = appStats?.deviceSpace()
            mutableState.update {
                it.copy(
                    usage = usage,
                    paths = source.paths(),
                    appStats = stats,
                    deviceSpace = space,
                )
            }
        }
    }

    /**
     * Empties the update cache and the staging caches. On success it tells the user through
     * [onCacheCleared] with the bytes freed, then runs [onDone]. On failure it shows the banner
     * and runs neither.
     */
    fun clearCaches(onDone: () -> Unit = {}) {
        mutableState.update { it.copy(clearing = true, cacheFailed = false) }
        viewModelScope.launch {
            val result = withContext(io) { source.clearCaches() }
            mutableState.update {
                it.copy(
                    clearing = false,
                    cacheFailed = result.failed,
                    clearedBytes = result.freedBytes,
                )
            }
            if (!result.failed) {
                onCacheCleared(result.freedBytes)
                onDone()
            }
            refresh()
        }
    }
}
