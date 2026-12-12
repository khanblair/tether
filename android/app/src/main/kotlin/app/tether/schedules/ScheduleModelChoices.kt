package app.tether.schedules

import app.tether.core.generated.ProviderView
import app.tether.session.ModelChoice
import app.tether.session.ModelGroup
import app.tether.session.ModelRef
import app.tether.session.canRunAgents

/** The first model that can run agent sessions, or null when no provider has one. */
internal fun List<ModelGroup>.firstRunnable(): ModelRef? =
    firstNotNullOfOrNull { group ->
        group.models.firstOrNull { it.canRunAgents }?.let { ModelRef(group.provider, it.id) }
    }

/** The provider and model the form names, if the groups still list it. */
internal fun List<ModelGroup>.findModel(form: ScheduleForm): Pair<ProviderView, ModelChoice>? =
    firstNotNullOfOrNull { group ->
        if (group.provider.name != form.provider) return@firstNotNullOfOrNull null
        group.models.firstOrNull { it.id == form.modelId }?.let { group.provider to it }
    }

/** The form's model as the shared model sheet marks it, or null when none is chosen. */
internal fun ScheduleForm.modelRef(): ModelRef? =
    ProviderView.entries
        .firstOrNull { it.name == provider }
        ?.takeIf { modelId.isNotBlank() }
        ?.let { ModelRef(it, modelId) }

/** The draft with the model's provider and ID. */
internal fun ScheduleDraft.withModel(model: ModelRef): ScheduleDraft =
    copy(provider = model.provider.name, modelId = model.modelId)
