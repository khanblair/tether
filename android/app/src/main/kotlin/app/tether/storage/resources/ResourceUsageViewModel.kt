package app.tether.storage.resources

import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.atomic.AtomicBoolean

/**
 * What the resource card shows. [usage] is null until a read works. [failed] is true when the
 * last read did not work; the card then shows "Unavailable" for every number.
 */
@Immutable
data class ResourceUiState(
    val loading: Boolean = true,
    val usage: AppResources? = null,
    val failed: Boolean = false,
    val cpuPercent: Int? = null,
)

/**
 * Reads the readout while the screen is visible, every [intervalMs], and on Refresh. The read
 * runs on [io]. At most one read runs at a time: a tick or Refresh that finds a read running
 * is skipped.
 */
class ResourceUsageViewModel(
    private val gateway: ResourceGateway,
    private val io: CoroutineDispatcher = Dispatchers.IO,
    private val intervalMs: Long = RESOURCE_REFRESH_MS,
    private val clockMs: () -> Long = { System.nanoTime() / NANOS_PER_MS },
) : ViewModel() {
    private val mutableState = MutableStateFlow(ResourceUiState())
    private val reading = AtomicBoolean(false)
    private var lastCpuMs: Long? = null
    private var lastAtMs = 0L

    /** The screen state. */
    val state: StateFlow<ResourceUiState> = mutableState.asStateFlow()

    /**
     * Reads now, then again after each [intervalMs]. It runs until the calling coroutine is
     * cancelled. The card calls it inside repeatOnLifecycle(STARTED), so it stops when the
     * screen is not visible. A failed read does not stop the loop.
     */
    suspend fun pollWhileVisible() {
        while (true) {
            readOnce()
            delay(intervalMs)
        }
    }

    /** Reads now, without waiting for the next tick. Skipped while a read is running. */
    fun refresh() {
        if (reading.get()) return
        viewModelScope.launch { readOnce() }
    }

    /** One read on [io]. Does nothing when another read is running. */
    private suspend fun readOnce() {
        if (!reading.compareAndSet(false, true)) return
        try {
            val usage = withContext(io) { readUsage() }
            val now = clockMs()
            val percent = cpuPercentBetween(lastCpuMs, usage?.cpuTimeMs, now - lastAtMs)
            lastCpuMs = usage?.cpuTimeMs
            lastAtMs = now
            mutableState.update {
                if (usage == null) {
                    ResourceUiState(loading = false, failed = true)
                } else {
                    ResourceUiState(loading = false, usage = usage, cpuPercent = percent)
                }
            }
        } finally {
            reading.set(false)
        }
    }

    /** The gateway read. Returns null when it fails, so one bad read never stops the loop. */
    private fun readUsage(): AppResources? =
        try {
            gateway.usage()
        } catch (_: ResourceReadException) {
            null
        }
}

private const val NANOS_PER_MS = 1_000_000L
