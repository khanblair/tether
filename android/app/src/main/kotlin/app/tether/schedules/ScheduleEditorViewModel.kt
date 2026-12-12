package app.tether.schedules

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.tether.session.ModelGroup
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import java.time.DateTimeException
import java.time.ZoneId

private const val LAST_HOUR = 23
private const val LAST_MINUTE = 59
private const val LAST_WEEKDAY = 7

/** A rule the form breaks. The first broken rule is the one a test or a caller sees. */
enum class ScheduleFormProblem {
    Title,
    Prompt,
    Project,
    Provider,
    Model,
    Hour,
    Minute,
    Spend,
    Day,
    TimeZone,
}

data class ScheduleForm(
    val title: String = "",
    val prompt: String = "",
    val projectId: String = "",
    val provider: String = "",
    val modelId: String = "",
    val frequency: ScheduleFrequency = ScheduleFrequency.Daily,
    val hour: String = "09",
    val minute: String = "00",
    val dayOfWeek: Int = 1,
    val timeZoneId: String = ZoneId.systemDefault().id,
    val requiresNetwork: Boolean = false,
    val permissionMode: SchedulePermission = SchedulePermission.Bypass,
    val maxSpendMinor: String = "",
    val templateId: String? = null,
) {
    /** The first rule this form breaks, or null when it can become a draft. */
    fun problem(): ScheduleFormProblem? =
        requiredTextProblem()
            ?: timeProblem()
            ?: spendProblem()
            ?: dayProblem()
            ?: if (isValidTimeZone(timeZoneId)) null else ScheduleFormProblem.TimeZone

    fun toDraft(): ScheduleDraft? {
        if (problem() != null) return null
        val hourNumber = hour.toInt()
        val minuteNumber = minute.toInt()
        return ScheduleDraft(
            title = title.trim(),
            prompt = prompt.trim(),
            projectId = projectId,
            provider = provider,
            modelId = modelId,
            recurrence =
                ScheduleRecurrence(
                    frequency = frequency,
                    hour = hourNumber,
                    minute = minuteNumber,
                    dayOfWeek = dayOfWeek.takeIf { frequency == ScheduleFrequency.Weekly },
                ),
            timeZoneId = timeZoneId.trim(),
            requiresNetwork = requiresNetwork,
            permissionMode = permissionMode,
            maxSpendMinor = spendMinor(),
            templateId = templateId,
        )
    }

    private fun requiredTextProblem(): ScheduleFormProblem? =
        when {
            title.isBlank() -> ScheduleFormProblem.Title
            prompt.isBlank() -> ScheduleFormProblem.Prompt
            projectId.isBlank() && templateId != null -> ScheduleFormProblem.Project
            provider.isBlank() -> ScheduleFormProblem.Provider
            modelId.isBlank() -> ScheduleFormProblem.Model
            else -> null
        }

    private fun timeProblem(): ScheduleFormProblem? =
        when {
            hour.toIntOrNull() !in 0..LAST_HOUR -> ScheduleFormProblem.Hour
            minute.toIntOrNull() !in 0..LAST_MINUTE -> ScheduleFormProblem.Minute
            else -> null
        }

    private fun spendProblem(): ScheduleFormProblem? {
        if (maxSpendMinor.isBlank()) return null
        val spend = spendMinor()
        return if (spend == null || spend <= 0L) ScheduleFormProblem.Spend else null
    }

    private fun dayProblem(): ScheduleFormProblem? =
        if (frequency == ScheduleFrequency.Weekly && dayOfWeek !in 1..LAST_WEEKDAY) {
            ScheduleFormProblem.Day
        } else {
            null
        }

    private fun spendMinor(): Long? =
        maxSpendMinor.trim().takeIf(String::isNotEmpty)?.toLongOrNull()
}

/** True when [id], once trimmed, names a zone the JVM knows. */
internal fun isValidTimeZone(id: String): Boolean =
    try {
        ZoneId.of(id.trim())
        true
    } catch (_: DateTimeException) {
        false
    }

enum class ScheduleEditorFailure { Load, Validation, TimeZone, Save }

data class ScheduleEditorState(
    val loading: Boolean = true,
    val saving: Boolean = false,
    val form: ScheduleForm = ScheduleForm(),
    val projects: List<ScheduleProjectChoice> = emptyList(),
    val models: List<ModelGroup> = emptyList(),
    val failure: ScheduleEditorFailure? = null,
)

/** Loads the saved task and choices; Save validates once, then writes through the gateway. */
class ScheduleEditorViewModel(
    private val gateway: ScheduleGateway,
    private val taskId: String?,
) : ViewModel() {
    private val mutableState = MutableStateFlow(ScheduleEditorState())
    val state: StateFlow<ScheduleEditorState> = mutableState

    init {
        load()
    }

    fun load() {
        viewModelScope.launch {
            mutate { it.copy(loading = true, failure = null) }
            try {
                val projects = gateway.projects()
                val models = gateway.models()
                val task = taskId?.let { gateway.get(it) }
                val first = models.firstRunnable()
                val form =
                    task?.draft?.toForm()
                        ?: ScheduleForm(
                            provider = first?.provider?.name.orEmpty(),
                            modelId = first?.modelId.orEmpty(),
                        )
                mutate {
                    it.copy(
                        loading = false,
                        projects = projects,
                        models = models,
                        form = form,
                    )
                }
            } catch (_: Exception) {
                mutate { it.copy(loading = false, failure = ScheduleEditorFailure.Load) }
            }
        }
    }

    /**
     * Reads the projects and models again and keeps the form as it is. The screen calls this on
     * resume, so a provider key added on the Providers screen shows in the model sheet.
     */
    fun refreshChoices() {
        if (mutableState.value.loading) return
        viewModelScope.launch {
            try {
                val projects = gateway.projects()
                val models = gateway.models()
                mutate { it.copy(projects = projects, models = models) }
            } catch (_: Exception) {
                // The choices stay as they were. A real load failure already shows its banner.
            }
        }
    }

    fun edit(change: (ScheduleForm) -> ScheduleForm) =
        mutate {
            it.copy(form = change(it.form), failure = null)
        }

    fun save(onSaved: (String) -> Unit) {
        val form = mutableState.value.form
        val draft = form.toDraft()
        if (draft == null) {
            mutate { it.copy(failure = form.rejectionFailure()) }
            return
        }
        viewModelScope.launch {
            mutate { it.copy(saving = true, failure = null) }
            try {
                val saved = taskId?.let { gateway.update(it, draft) } ?: gateway.create(draft)
                mutate { it.copy(saving = false) }
                onSaved(saved.id)
            } catch (_: Exception) {
                mutate { it.copy(saving = false, failure = ScheduleEditorFailure.Save) }
            }
        }
    }

    private inline fun mutate(change: (ScheduleEditorState) -> ScheduleEditorState) {
        mutableState.value = change(mutableState.value)
    }
}

/** A time zone the JVM cannot read gets its own message. Every other rule shares one. */
internal fun ScheduleForm.rejectionFailure(): ScheduleEditorFailure =
    if (isValidTimeZone(timeZoneId)) {
        ScheduleEditorFailure.Validation
    } else {
        ScheduleEditorFailure.TimeZone
    }

private fun ScheduleDraft.toForm(): ScheduleForm =
    ScheduleForm(
        title = title,
        prompt = prompt,
        projectId = projectId,
        provider = provider,
        modelId = modelId,
        frequency = recurrence.frequency,
        hour = recurrence.hour.toString().padStart(2, '0'),
        minute = recurrence.minute.toString().padStart(2, '0'),
        dayOfWeek = recurrence.dayOfWeek ?: 1,
        timeZoneId = timeZoneId,
        requiresNetwork = requiresNetwork,
        permissionMode = permissionMode,
        maxSpendMinor = maxSpendMinor?.toString().orEmpty(),
        templateId = templateId,
    )
