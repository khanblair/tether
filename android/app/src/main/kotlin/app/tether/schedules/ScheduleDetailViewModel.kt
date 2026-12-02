package app.tether.schedules

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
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

/** The task and durable history refresh together after each user action. */
class ScheduleDetailViewModel(
    private val gateway: ScheduleGateway,
    private val taskId: String,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ScheduleDetailState())
    val state: StateFlow<ScheduleDetailState> = mutableState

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

    private inline fun mutate(change: (ScheduleDetailState) -> ScheduleDetailState) {
        mutableState.value = change(mutableState.value)
    }
}
