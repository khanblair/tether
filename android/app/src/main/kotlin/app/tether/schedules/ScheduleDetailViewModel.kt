package app.tether.schedules

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

enum class ScheduleDetailFailure { Load, Action, Run, Delete }

data class ScheduleDetailState(
    val loading: Boolean = true,
    val busy: Boolean = false,
    val task: ScheduleTask? = null,
    val history: List<ScheduleRun> = emptyList(),
    val failure: ScheduleDetailFailure? = null,
    val missingRequirement: ScheduleRequirement? = null,
)

/**
 * The task and durable history refresh together after each user action. While a run is queued or
 * running, the history is read again every [ACTIVE_RUN_REFRESH_MILLIS], so the screen leaves
 * Running by itself when the run ends.
 */
class ScheduleDetailViewModel(
    private val gateway: ScheduleGateway,
    private val taskId: String,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ScheduleDetailState())
    val state: StateFlow<ScheduleDetailState> = mutableState
    private var watching: Job? = null

    init {
        refresh()
    }

    fun refresh() {
        viewModelScope.launch {
            mutate { it.copy(loading = true, failure = null, missingRequirement = null) }
            try {
                val task = gateway.get(taskId)
                val history = gateway.history(taskId)
                mutate { it.copy(loading = false, task = task, history = history) }
                watchActiveRun(history)
            } catch (_: Exception) {
                mutate { it.copy(loading = false, failure = ScheduleDetailFailure.Load) }
            }
        }
    }

    fun setEnabled(enabled: Boolean) =
        action(ScheduleDetailFailure.Action) {
            gateway.setEnabled(taskId, enabled)
        }

    fun runNow() =
        action(ScheduleDetailFailure.Run) {
            gateway.runNow(taskId)
        }

    fun stop() =
        action(ScheduleDetailFailure.Run) {
            gateway.stop(taskId)
        }

    fun delete(onDeleted: () -> Unit) {
        viewModelScope.launch {
            mutate { it.copy(busy = true, failure = null, missingRequirement = null) }
            try {
                gateway.delete(taskId)
                mutate { it.copy(busy = false) }
                onDeleted()
            } catch (_: Exception) {
                mutate { it.copy(busy = false, failure = ScheduleDetailFailure.Delete) }
            }
        }
    }

    private fun action(
        failure: ScheduleDetailFailure,
        block: suspend () -> Unit,
    ) {
        viewModelScope.launch {
            mutate { it.copy(busy = true, failure = null, missingRequirement = null) }
            try {
                block()
                val task = gateway.get(taskId)
                val history = gateway.history(taskId)
                mutate { it.copy(busy = false, task = task, history = history) }
                watchActiveRun(history)
            } catch (error: MissingScheduleRequirement) {
                mutate {
                    it.copy(
                        busy = false,
                        failure = failure,
                        missingRequirement = error.requirement,
                    )
                }
            } catch (_: Exception) {
                mutate { it.copy(busy = false, failure = failure) }
            }
        }
    }

    /** Starts one watcher while [history] holds an active run. It stops when no run is active. */
    private fun watchActiveRun(history: List<ScheduleRun>) {
        if (watching?.isActive == true || history.none(ScheduleRun::isActive)) return
        watching =
            viewModelScope.launch {
                var active = true
                while (active) {
                    delay(ACTIVE_RUN_REFRESH_MILLIS)
                    active = readHistoryOnce()
                }
            }
    }

    /** Reads the history and the task once. Returns true while a run is still active. */
    private suspend fun readHistoryOnce(): Boolean =
        try {
            val history = gateway.history(taskId)
            val task = gateway.get(taskId)
            mutate { it.copy(task = task, history = history) }
            history.any(ScheduleRun::isActive)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            false
        }

    private inline fun mutate(change: (ScheduleDetailState) -> ScheduleDetailState) {
        mutableState.value = change(mutableState.value)
    }

    internal companion object {
        /** How often the history is read again while a run is active. */
        const val ACTIVE_RUN_REFRESH_MILLIS = 2_000L
    }
}

/** A run that is still going: queued, or running. A run waiting for approval has settled. */
private val ScheduleRun.isActive: Boolean
    get() = status == ScheduleRunStatus.Queued || status == ScheduleRunStatus.Running
