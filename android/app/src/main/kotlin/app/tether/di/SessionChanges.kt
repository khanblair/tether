package app.tether.di

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/**
 * A signal that sessions changed. Lists collect [changes] while they are on screen and read their
 * sessions again. A signal sent while no list is on screen is not kept; those lists read again
 * when they resume.
 */
class SessionChanges {
    private val events = MutableSharedFlow<Unit>(extraBufferCapacity = BUFFER)

    /** Fires once for each change. */
    val changes: SharedFlow<Unit> = events.asSharedFlow()

    /** Announces a change. It is safe to call from any thread. */
    fun notifySessionsChanged() {
        events.tryEmit(Unit)
    }

    private companion object {
        const val BUFFER = 8
    }
}
