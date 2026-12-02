package app.tether.drawer

import app.tether.core.generated.DrawerRuntime
import app.tether.core.generated.DrawerRuntimeInterface
import app.tether.core.generated.DrawerVisibilityView
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** Optional drawer items. The Rust store owns the saved copy. */
class DrawerPreferences internal constructor(
    private val runtime: Lazy<DrawerRuntimeInterface>,
    private val scope: CoroutineScope,
    private val io: CoroutineDispatcher,
    private val onFailure: () -> Unit,
) {
    constructor(
        databasePath: String,
        scope: CoroutineScope,
        onFailure: () -> Unit,
    ) : this(
        runtime = lazy { DrawerRuntime(databasePath) },
        scope = scope,
        io = Dispatchers.IO,
        onFailure = onFailure,
    )

    private val writes = Mutex()

    @Volatile private var edits = 0L
    private var lastSaved = DEFAULT_VISIBILITY
    private val mutableVisibility = MutableStateFlow(DEFAULT_VISIBILITY)
    val visibility: StateFlow<DrawerVisibilityView> = mutableVisibility

    init {
        scope.launch {
            try {
                val saved = withContext(io) { runtime.value.visibility() }
                writes.withLock {
                    lastSaved = saved
                    if (edits == 0L) mutableVisibility.value = saved
                }
            } catch (_: Exception) {
                onFailure()
            }
        }
    }

    fun update(change: (DrawerVisibilityView) -> DrawerVisibilityView) {
        mutableVisibility.value = change(mutableVisibility.value)
        edits++
        scope.launch(io) {
            writes.withLock {
                try {
                    lastSaved = runtime.value.setVisibility(mutableVisibility.value)
                } catch (_: Exception) {
                    mutableVisibility.value = lastSaved
                    onFailure()
                }
            }
        }
    }

    fun restoreDefaults() {
        update { DEFAULT_VISIBILITY }
    }
}

private val DEFAULT_VISIBILITY =
    DrawerVisibilityView(
        projects = true,
        attention = true,
        cost = true,
        runs = true,
        artifacts = true,
        schedules = true,
        skills = true,
        sessions = true,
    )
